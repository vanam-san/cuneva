//! Backup and restore commands (Phase 4, PROJECT_SHEET §5).
//!
//! Files the user picks arrive as the string the system dialog returned: a `content://` URI on
//! Android (Storage Access Framework). They are opened here through the fs plugin, which turns
//! such a URI into an ordinary file handle, so a backup never crosses the IPC bridge as bytes.
//! Backups kept on this device are named by the ids [`BackupStore::list`] returns.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager, State, Url};
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

use crate::access::{AccessStatus, Vault};
use crate::backup::store::{BackupStatus, BackupStore, Kind, LocalBackup};
use crate::backup::{self, BackupSummary, WorkDir, crypt};
use crate::database::repo::meta;
use crate::error::{AppError, AppResult};

type V<'a> = State<'a, Vault>;
type B<'a> = State<'a, BackupStore>;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Accept a file location from a system dialog. On Android only a `content://` URI; on a computer
/// an absolute path outside the app's own data folder, so a command can never overwrite or read
/// the data file, the access file or the kept backups.
pub(crate) fn check_location(location: &str, data_dir: &Path, android: bool) -> AppResult<()> {
    let refused = || AppError::Invalid("choose the file with the system file picker".into());
    if is_document(location, android) {
        return Ok(());
    }
    if android {
        return Err(refused());
    }
    let path = Path::new(location);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
        || path.starts_with(data_dir)
        || resolves_into(path, data_dir)
    {
        return Err(refused());
    }
    Ok(())
}

/// Whether `location` is a document that Android's file picker gave out. Only Android has those: on a
/// computer, or when it is not a valid URI, such text would be used as a relative path.
pub(crate) fn is_document(location: &str, android: bool) -> bool {
    android && Url::parse(location).is_ok_and(|url| url.scheme() == "content")
}

/// Whether `path` ends up inside `dir` once the file system has resolved it. Comparing the text is
/// not enough: Windows ignores case and has short (8.3) names, and links can point anywhere. A
/// file that does not exist yet is judged by its folder; a folder that does not exist cannot be
/// opened either.
fn resolves_into(path: &Path, dir: &Path) -> bool {
    let Ok(dir) = dir.canonicalize() else {
        return false;
    };
    let inside = |p: &Path| p.canonicalize().is_ok_and(|p| p.starts_with(&dir));
    inside(path) || path.parent().is_some_and(inside)
}

/// Open a location from an open dialog for reading. To write, use [`write_out`].
pub(crate) fn open_location(app: &AppHandle, location: &str) -> AppResult<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    open_with(app, location, options)
}

fn open_with(app: &AppHandle, location: &str, options: OpenOptions) -> AppResult<File> {
    let data_dir = app.path().app_data_dir()?;
    check_location(location, &data_dir, cfg!(target_os = "android"))?;
    let Ok(path) = FilePath::from_str(location);
    app.fs()
        .open(path, options)
        .map_err(|e| AppError::Io(io::Error::new(e.kind(), format!("{e}"))))
}

/// Let `write` fill the file at `location`, a location from a save dialog. On a computer an
/// existing file is replaced only once the new one is complete (see [`replace_file`]). Android
/// gives access to the chosen document alone, so there it is overwritten in place.
pub(crate) fn write_out(
    app: &AppHandle,
    location: &str,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> AppResult<()> {
    let android = cfg!(target_os = "android");
    if !is_document(location, android) {
        check_location(location, &app.path().app_data_dir()?, android)?;
        return Ok(replace_file(Path::new(location), write)?);
    }
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let mut out = open_with(app, location, options)?;
    write(&mut out)?;
    out.flush()?;
    // Some document providers hand out descriptors that cannot be synced; the data is written.
    if let Err(e) = out.sync_all() {
        log::debug!("sync after export: {e}");
    }
    Ok(())
}

/// Write a new file next to `path`, flush it to disk and rename it over `path`. If anything fails
/// (a full disk, a removed drive), a file that was already there is unchanged.
fn replace_file(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    // Replace the file a link points to, not the link. Some Windows drives cannot resolve a path.
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let existing = match std::fs::metadata(&path) {
        Ok(meta) if !meta.is_file() => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a regular file",
            ));
        }
        Ok(meta) => {
            // A rename would also replace a write-protected file. Opening it, without changing
            // it, refuses that.
            std::fs::OpenOptions::new().write(true).open(&path)?;
            Some(meta)
        }
        // A link to a missing file, for example on a drive that is not connected, stays a link.
        Err(e) if e.kind() == io::ErrorKind::NotFound && !path.is_symlink() => None,
        Err(e) => return Err(e),
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = path.with_file_name(format!(".cuneva-export-{}-{nanos}.tmp", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    // Only for this user until it has the permissions of the file it replaces.
    #[cfg(unix)]
    if existing.is_some() {
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    #[cfg(not(unix))]
    let _ = existing;
    let mut out = options.open(&tmp)?;
    let done = (|| {
        #[cfg(unix)]
        if let Some(old) = existing {
            keep_access(&out, &old);
        }
        write(&mut out)?;
        out.flush()?;
        match out.sync_all() {
            // The file system cannot sync; nothing says that the data is not written.
            Err(e) if cannot_sync(&e) => {
                log::debug!("sync after export: {e}");
            }
            synced => synced?,
        }
        // Windows does not rename a file that is still open.
        drop(out);
        std::fs::rename(&tmp, &path)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return done;
    }
    // Make the rename itself durable, where a folder can be opened this way.
    if let Some(Ok(dir)) = path.parent().map(File::open) {
        let _ = dir.sync_all();
    }
    Ok(())
}

/// Give `new` the group and permissions of the file it replaces. Without the same group, nobody
/// gets access through the group.
#[cfg(unix)]
fn keep_access(new: &File, old: &std::fs::Metadata) {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let same_group = new.metadata().is_ok_and(|m| m.gid() == old.gid())
        || std::os::unix::fs::fchown(new, None, Some(old.gid())).is_ok();
    let mode = old.mode() & if same_group { 0o777 } else { 0o707 };
    // Drives without permissions refuse this.
    if let Err(e) = new.set_permissions(std::fs::Permissions::from_mode(mode)) {
        log::debug!("permissions of an export: {e}");
    }
}

/// Whether the drive has no way to sync a file, as opposed to failing to write it.
fn cannot_sync(e: &io::Error) -> bool {
    // ERROR_INVALID_FUNCTION and ERROR_NOT_SUPPORTED, which have no `ErrorKind`.
    let windows = cfg!(windows) && matches!(e.raw_os_error(), Some(1 | 50));
    windows
        || matches!(
            e.kind(),
            io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput
        )
}

/// Copy a finished local backup file to the user's chosen location.
fn copy_out(app: &AppHandle, from: &Path, target: &str) -> AppResult<()> {
    let mut input = File::open(from)?;
    write_out(app, target, |out| io::copy(&mut input, out).map(drop))
}

fn audit(vault: &Vault, action: &str, detail: &str) {
    if let Err(e) = vault.conn().and_then(|c| meta::audit(&c, action, detail)) {
        log::warn!("audit log: {e}");
    }
}

#[tauri::command(async)]
pub fn backup_status(vault: V<'_>, store: B<'_>) -> AppResult<BackupStatus> {
    let has_data = meta::has_user_data(&*vault.conn()?)?;
    store.status(now_ms(), has_data)
}

#[tauri::command(async)]
pub fn backup_list(vault: V<'_>, store: B<'_>) -> AppResult<Vec<LocalBackup>> {
    vault.access().require_unlocked()?;
    store.list()
}

/// Make the daily automatic backup, if automatic backups are on and one is due. The UI calls
/// it after unlocking.
#[tauri::command(async)]
pub fn backup_auto(vault: V<'_>, store: B<'_>) -> AppResult<Option<LocalBackup>> {
    let conn = vault.conn()?;
    let now = now_ms();
    if !store.auto_enabled()? || !store.auto_due(now)? {
        return Ok(None);
    }
    store.create(&conn, Kind::Auto, now).map(Some)
}

/// Export a backup to `target`, a location from the save dialog. Encrypted when encryption is
/// on; refused until the user has chosen.
#[tauri::command(async)]
pub fn backup_export(
    app: AppHandle,
    vault: V<'_>,
    store: B<'_>,
    target: String,
) -> AppResult<BackupSummary> {
    vault.access().require_unlocked()?;
    store.require_choice()?;
    let work = WorkDir::new(store.root())?;
    let (file, summary) = {
        let conn = vault.conn()?;
        let (file, manifest, size_bytes, encrypted) =
            store.write_into(&conn, &work, &app.package_info().version.to_string())?;
        let (accounts, transactions) = backup::counts(&conn)?;
        let summary = BackupSummary {
            app_version: manifest.app_version,
            schema_version: manifest.schema_version,
            db_id: manifest.db_id,
            created_at: manifest.created_at,
            platform: manifest.platform,
            accounts,
            transactions,
            size_bytes,
            encrypted,
        };
        (file, summary)
    };
    copy_out(&app, &file, &target)?;
    store.record_export(now_ms())?;
    audit(
        &vault,
        "backup_exported",
        if summary.encrypted {
            "encrypted"
        } else {
            "not encrypted"
        },
    );
    log::info!("backup exported ({} bytes)", summary.size_bytes);
    Ok(summary)
}

/// Save a copy of a backup kept on this device to `target`.
#[tauri::command(async)]
pub fn backup_export_local(
    app: AppHandle,
    vault: V<'_>,
    store: B<'_>,
    id: String,
    target: String,
) -> AppResult<()> {
    vault.access().require_unlocked()?;
    store.require_choice()?;
    let path = store.path_of(&id)?;
    // A kept backup made before encryption was switched on is encrypted on the way out. One
    // that is already encrypted leaves as it is (it keeps the password it was made with).
    match store.encryption()? {
        Some(key) if !crypt::file_is_encrypted(&path)? => {
            let work = WorkDir::new(store.root())?;
            let sealed = work.path().join(format!("copy.{}", backup::EXTENSION));
            crypt::encrypt_file(&path, &sealed, &key)?;
            copy_out(&app, &sealed, &target)?;
        }
        _ => copy_out(&app, &path, &target)?,
    }
    store.record_export(now_ms())?;
    audit(&vault, "backup_exported", &id);
    Ok(())
}

/// Read and validate a backup without restoring it, for the confirmation step. Works while
/// unlocked and during first-run setup.
#[tauri::command(async)]
pub fn backup_inspect(
    app: AppHandle,
    vault: V<'_>,
    store: B<'_>,
    source: String,
    backup_password: Option<String>,
) -> AppResult<BackupSummary> {
    vault.require_unlocked_or_setup()?;
    let mut input = open_location(&app, &source)?;
    Ok(backup::stage(&mut input, store.root(), backup_password.as_deref())?.summary)
}

/// Restore a backup the user picked, replacing the data. Needs the current admin password, and
/// the backup password when the file is encrypted.
#[tauri::command(async)]
pub fn backup_restore(
    app: AppHandle,
    vault: V<'_>,
    store: B<'_>,
    source: String,
    password: String,
    backup_password: Option<String>,
) -> AppResult<BackupSummary> {
    vault.access().require_unlocked()?;
    let mut input = open_location(&app, &source)?;
    backup::restore_existing(
        &vault,
        &store,
        &mut input,
        &password,
        backup_password.as_deref(),
        now_ms(),
    )
}

/// Restore a backup kept on this device. Needs the current admin password, and the backup
/// password when it is encrypted.
#[tauri::command(async)]
pub fn backup_restore_local(
    vault: V<'_>,
    store: B<'_>,
    id: String,
    password: String,
    backup_password: Option<String>,
) -> AppResult<BackupSummary> {
    vault.access().require_unlocked()?;
    let mut input = File::open(store.path_of(&id)?)?;
    backup::restore_existing(
        &vault,
        &store,
        &mut input,
        &password,
        backup_password.as_deref(),
        now_ms(),
    )
}

/// Turn backup encryption on (with a new backup password, or the one set before) or off (the
/// user has accepted unencrypted backups).
#[tauri::command(async)]
pub fn backup_set_encryption(
    vault: V<'_>,
    store: B<'_>,
    enabled: bool,
    password: Option<String>,
) -> AppResult<BackupStatus> {
    vault.access().require_unlocked()?;
    let changing = enabled && password.is_some();
    store.set_encryption(enabled, password.as_deref())?;
    audit(
        &vault,
        "backup_encryption",
        match (enabled, changing) {
            (true, true) => "on, new backup password",
            (true, false) => "on",
            (false, _) => "off",
        },
    );
    let has_data = meta::has_user_data(&*vault.conn()?)?;
    store.status(now_ms(), has_data)
}

/// Turn the automatic daily backups on or off.
#[tauri::command(async)]
pub fn backup_set_auto(vault: V<'_>, store: B<'_>, enabled: bool) -> AppResult<BackupStatus> {
    vault.access().require_unlocked()?;
    store.set_auto(enabled)?;
    audit(&vault, "backup_auto", if enabled { "on" } else { "off" });
    let has_data = meta::has_user_data(&*vault.conn()?)?;
    store.status(now_ms(), has_data)
}

/// First run: restore a backup and set a new admin password (or none, D26), then unlock. An
/// encrypted backup also needs its backup password.
#[tauri::command(async)]
pub fn access_setup_restore(
    app: AppHandle,
    vault: V<'_>,
    store: B<'_>,
    source: String,
    password: Option<String>,
    backup_password: Option<String>,
) -> AppResult<AccessStatus> {
    vault.require_setup()?;
    let mut input = open_location(&app, &source)?;
    backup::restore_fresh(
        &vault,
        &store,
        &mut input,
        password.as_deref(),
        backup_password.as_deref(),
        now_ms(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_are_limited() {
        // Windows needs a drive letter for an absolute path.
        let drive = if cfg!(windows) { "C:" } else { "" };
        let data = std::path::PathBuf::from(format!("{drive}/data/app/files"));
        let data = data.as_path();
        let uri = "content://com.android.providers.downloads.documents/document/14";
        assert!(check_location(uri, data, true).is_ok());
        assert!(
            check_location(uri, data, false).is_err(),
            "only Android has documents"
        );
        // Not a valid URI, so it would be opened as a path. Windows follows the dots.
        for path in ["content://[/../../x", "content://a b/../x", "content:"] {
            assert!(check_location(path, data, false).is_err(), "{path}");
        }
        assert!(check_location("content://[/../../x", data, true).is_err());
        assert!(
            check_location("/sdcard/Download/b.cunevabak", data, true).is_err(),
            "Android: URIs only"
        );
        let elsewhere = format!("{drive}/home/me/b.cunevabak");
        assert!(check_location(&elsewhere, data, false).is_ok());
        for bad in [
            format!("{drive}/data/app/files/cuneva.db"),
            format!("{drive}/data/app/files/backups/auto/x.cunevabak"),
            format!("{drive}/home/me/../../data/app/files/access.json"),
            "relative/b.cunevabak".into(),
            String::new(),
        ] {
            assert!(check_location(&bad, data, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_data_folder_is_refused_however_it_is_spelled() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("Data");
        std::fs::create_dir(&data).unwrap();
        std::fs::write(data.join("cuneva.db"), b"x").unwrap();
        let text = |p: std::path::PathBuf| p.to_string_lossy().into_owned();

        assert!(check_location(&text(root.path().join("new.cunevabak")), &data, false).is_ok());
        assert!(check_location(&text(data.join("cuneva.db")), &data, false).is_err());

        #[cfg(windows)]
        for spelled in [
            "data\\CUNEVA.DB",
            "DATA\\new.cunevabak",
            "data\\cuneva.db::$DATA",
        ] {
            let path = text(root.path().join(spelled));
            assert!(check_location(&path, &data, false).is_err(), "{path}");
        }

        #[cfg(unix)]
        {
            let link = root.path().join("link");
            std::os::unix::fs::symlink(&data, &link).unwrap();
            for name in ["cuneva.db", "new.cunevabak"] {
                assert!(
                    check_location(&text(link.join(name)), &data, false).is_err(),
                    "{name}"
                );
            }
            let file = root.path().join("file.cunevabak");
            std::os::unix::fs::symlink(data.join("cuneva.db"), &file).unwrap();
            assert!(check_location(&text(file), &data, false).is_err());
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn an_export_replaces_an_older_file_only_when_it_is_complete() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("b.cunevabak");
        replace_file(&file, |out| out.write_all(b"old backup")).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"old backup");

        // The disk is full halfway.
        let failed = replace_file(&file, |out| {
            out.write_all(b"ne")?;
            assert_eq!(std::fs::read(&file)?, b"old backup");
            Err(io::ErrorKind::StorageFull.into())
        });
        assert_eq!(failed.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read(&file).unwrap(), b"old backup");
        assert_eq!(names(dir.path()), ["b.cunevabak"]);

        replace_file(&file, |out| out.write_all(b"new")).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new");
        assert_eq!(names(dir.path()), ["b.cunevabak"]);
    }

    #[test]
    fn a_failed_first_export_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("b.cunevabak");
        assert!(replace_file(&file, |_| Err(io::ErrorKind::StorageFull.into())).is_err());
        assert!(names(dir.path()).is_empty());
        assert!(replace_file(dir.path(), |_| Ok(())).is_err(), "a folder");
        assert!(names(dir.path()).is_empty());
    }

    #[test]
    fn a_failed_rename_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("b.cunevabak");
        // A folder takes the name while the export is written.
        let failed = replace_file(&file, |out| {
            std::fs::create_dir(&file)?;
            std::fs::write(file.join("x"), b"x")?;
            out.write_all(b"new")
        });
        assert!(failed.is_err());
        assert!(file.is_dir());
        assert_eq!(names(dir.path()), ["b.cunevabak"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_held_by_another_program_is_kept() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("b.cunevabak");
        std::fs::write(&file, b"old").unwrap();
        // Others may read and write it, but not delete or rename it.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(3)
            .open(&file)
            .unwrap();
        assert!(replace_file(&file, |out| out.write_all(b"new")).is_err());
        drop(held);
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        assert_eq!(names(dir.path()), ["b.cunevabak"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_missing_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(dir.path().join("not connected/b.cunevabak"), &link).unwrap();
        assert!(replace_file(&link, |out| out.write_all(b"new")).is_err());
        assert!(link.is_symlink());
        assert_eq!(names(dir.path()), ["link"]);
    }

    #[test]
    fn a_write_protected_file_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("b.cunevabak");
        std::fs::write(&file, b"old").unwrap();
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
        // The administrator (the test container) may write to it all the same.
        if std::fs::OpenOptions::new().write(true).open(&file).is_ok() {
            return;
        }
        assert!(replace_file(&file, |out| out.write_all(b"new")).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        assert_eq!(names(dir.path()), ["b.cunevabak"]);
        // Windows cannot delete a write-protected file when the test folder is removed.
        #[cfg(windows)]
        {
            let mut permissions = std::fs::metadata(&file).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            permissions.set_readonly(false);
            std::fs::set_permissions(&file, permissions).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_export_keeps_links_and_permissions() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let real = elsewhere.path().join("real.cunevabak");
        std::fs::write(&real, b"old").unwrap();
        // Only the administrator (the test container) can choose any group.
        let _ = std::os::unix::fs::chown(&real, None, Some(12345));
        let group = std::fs::metadata(&real).unwrap().gid();
        // 0666 is more than the usual umask leaves, 0600 is less than a new file gets.
        for mode in [0o600, 0o666] {
            std::fs::write(&real, b"old").unwrap();
            std::fs::set_permissions(&real, std::fs::Permissions::from_mode(mode)).unwrap();
            let link = dir.path().join("link");
            let _ = std::fs::remove_file(&link);
            std::os::unix::fs::symlink(&real, &link).unwrap();

            replace_file(&link, |out| {
                let now = out.metadata()?.permissions().mode() & 0o777;
                assert_eq!(now & !mode, 0, "{now:o} while writing");
                out.write_all(b"new")
            })
            .unwrap();
            assert!(link.symlink_metadata().unwrap().is_symlink());
            assert_eq!(std::fs::read(&real).unwrap(), b"new");
            let kept = std::fs::metadata(&real).unwrap().permissions().mode();
            assert_eq!(kept & 0o777, mode);
            assert_eq!(std::fs::metadata(&real).unwrap().gid(), group);
            assert_eq!(names(elsewhere.path()), ["real.cunevabak"]);
        }
    }
}
