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

use tauri::{AppHandle, Manager, State};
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
    if location.starts_with("content://") {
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

pub(crate) fn open_location(app: &AppHandle, location: &str, write: bool) -> AppResult<File> {
    let data_dir = app.path().app_data_dir()?;
    check_location(location, &data_dir, cfg!(target_os = "android"))?;
    let Ok(path) = FilePath::from_str(location);
    let mut options = OpenOptions::new();
    if write {
        options.write(true).create(true).truncate(true);
    } else {
        options.read(true);
    }
    app.fs()
        .open(path, options)
        .map_err(|e| AppError::Io(io::Error::new(e.kind(), format!("{e}"))))
}

/// Copy a finished local backup file to the user's chosen location.
fn copy_out(app: &AppHandle, from: &Path, target: &str) -> AppResult<()> {
    let mut out = open_location(app, target, true)?;
    io::copy(&mut File::open(from)?, &mut out)?;
    out.flush()?;
    // Some document providers hand out descriptors that cannot be synced; the data is written.
    if let Err(e) = out.sync_all() {
        log::debug!("sync after export: {e}");
    }
    Ok(())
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
    let mut input = open_location(&app, &source, false)?;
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
    let mut input = open_location(&app, &source, false)?;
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
    let mut input = open_location(&app, &source, false)?;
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
        assert!(check_location(uri, data, false).is_ok());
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
}
