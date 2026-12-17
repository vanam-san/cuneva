//! Backups kept on this device (PROJECT_SHEET D8): automatic daily backups (when switched on)
//! and the safety backups made before every restore, in `app_data_dir/backups/`. They are
//! app-private, so uninstalling the app deletes them; the reminder to export a copy exists for
//! that reason.
//!
//! `state.json` also holds the backup settings: whether backups are encrypted, the backup key
//! (public part only, see [`super::crypt`]) and whether automatic backups are on.
//!
//! ```text
//! backups/auto/auto-<unix ms>-<id>.cunevabak       newest 7 kept
//! backups/safety/safety-<unix ms>-<id>.cunevabak   newest 3 kept
//! backups/state.json                               last export, settings, public backup key
//! backups/work-<id>/                               one export or restore in progress
//! ```

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;

use super::crypt::{self, KeyInfo};
use super::{EXTENSION, MANIFEST_ENTRY, Manifest, WorkDir, write_backup};
use crate::access::store::write_atomically;
use crate::access::verifier::Cost;
use crate::error::{AppError, AppResult};
use crate::ids::new_id;

pub const AUTO_KEEP: usize = 7;
pub const SAFETY_KEEP: usize = 3;
/// An automatic backup is due when the newest one is at least this old.
pub const AUTO_INTERVAL_MS: u64 = 24 * 60 * 60 * 1000;
/// Remind the user to export a copy when the last export is at least this old.
pub const REMINDER_AFTER_MS: u64 = 30 * 24 * 60 * 60 * 1000;

const STATE_FILE: &str = "state.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Auto,
    Safety,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Auto, Kind::Safety];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Auto => "auto",
            Kind::Safety => "safety",
        }
    }

    pub fn keep(self) -> usize {
        match self {
            Kind::Auto => AUTO_KEEP,
            Kind::Safety => SAFETY_KEEP,
        }
    }
}

/// A backup file kept on this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalBackup {
    /// `<kind>/<file name>`, the handle the frontend passes back.
    pub id: String,
    pub kind: Kind,
    pub file_name: String,
    /// Unix milliseconds, from the file name.
    pub created_ms: u64,
    /// From the manifest; unknown for an encrypted backup until it is opened.
    pub app_version: Option<String>,
    pub schema_version: Option<i64>,
    pub size_bytes: u64,
    pub encrypted: bool,
}

/// What the Backup page and the export reminder need.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub last_export_ms: Option<u64>,
    pub last_auto_ms: Option<u64>,
    /// There is data and no export in the last 30 days.
    pub reminder_due: bool,
    /// The user has confirmed they understand backups are not encrypted.
    pub warning_acknowledged: bool,
    /// New backups are encrypted with the backup password.
    pub encrypted: bool,
    /// A backup password has been set (it is kept even while encryption is off).
    pub has_backup_password: bool,
    /// Automatic daily backups are on.
    pub auto_enabled: bool,
    /// The user has chosen encrypted or unencrypted backups; exports wait for that choice.
    pub choice_made: bool,
    pub auto_keep: usize,
    pub safety_keep: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    #[serde(default)]
    last_export_ms: Option<u64>,
    #[serde(default)]
    warning_acknowledged: bool,
    #[serde(default)]
    key: Option<KeyInfo>,
    #[serde(default)]
    encrypt: bool,
    #[serde(default)]
    auto_enabled: bool,
}

impl State {
    fn encryption(&self) -> Option<&KeyInfo> {
        self.key.as_ref().filter(|_| self.encrypt)
    }

    fn choice_made(&self) -> bool {
        self.encryption().is_some() || self.warning_acknowledged
    }
}

pub struct BackupStore {
    root: PathBuf,
    state: Mutex<State>,
    /// Argon2id cost for a new backup password.
    cost: Cost,
}

/// `auto-0001800000000000-<id>.cunevabak` → (Auto, 1800000000000). Anything else → None.
fn parse_name(kind: Kind, name: &str) -> Option<u64> {
    let rest = name
        .strip_prefix(kind.name())?
        .strip_prefix('-')?
        .strip_suffix(&format!(".{EXTENSION}"))?;
    let (ms, id) = rest.split_once('-')?;
    if ms.len() != 16 || !ms.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return None;
    }
    ms.parse().ok()
}

/// The manifest of a kept backup, or `None` when it is encrypted.
fn read_manifest(path: &Path) -> AppResult<Option<Manifest>> {
    if crypt::file_is_encrypted(path)? {
        return Ok(None);
    }
    let mut archive = ZipArchive::new(File::open(path)?)
        .map_err(|e| AppError::Invalid(format!("backup file: {e}")))?;
    let entry = archive
        .by_name(MANIFEST_ENTRY)
        .map_err(|e| AppError::Invalid(format!("backup file: {e}")))?;
    let mut bytes = Vec::new();
    entry.take(64 * 1024).read_to_end(&mut bytes)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| AppError::Invalid(format!("backup manifest: {e}")))
}

impl BackupStore {
    /// Open the backup folder, creating it, and remove work folders left by an interrupted
    /// export or restore.
    pub fn open(root: &Path) -> AppResult<Self> {
        Self::open_with(root, Cost::DEFAULT)
    }

    /// [`open`](Self::open) with another Argon2id cost (tests use a cheap one).
    pub fn open_with(root: &Path, cost: Cost) -> AppResult<Self> {
        for kind in Kind::ALL {
            fs::create_dir_all(root.join(kind.name()))?;
        }
        for entry in fs::read_dir(root)?.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(WorkDir::PREFIX) {
                log::info!(
                    "removing an unfinished backup work folder {}",
                    name.to_string_lossy()
                );
                if let Err(e) = fs::remove_dir_all(entry.path()) {
                    log::warn!("could not remove it: {e}");
                }
            }
        }
        let state = match fs::read(root.join(STATE_FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                log::warn!("backup state unreadable, starting over: {e}");
                State::default()
            }),
            Err(_) => State::default(),
        };
        Ok(Self {
            root: root.to_path_buf(),
            state: Mutex::new(state),
            cost,
        })
    }

    /// The backup folder; work folders for exports and restores are made inside it, on the same
    /// file system as the data file, so the final rename is atomic.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn state(&self) -> AppResult<std::sync::MutexGuard<'_, State>> {
        self.state
            .lock()
            .map_err(|_| AppError::Invalid("backup state lock poisoned".into()))
    }

    fn save_state(&self, state: &State) -> AppResult<()> {
        let json = serde_json::to_vec_pretty(state)
            .map_err(|e| AppError::Invalid(format!("backup state encoding: {e}")))?;
        write_atomically(&self.root.join(STATE_FILE), &json)
    }

    /// File names of one kind, newest first.
    fn names(&self, kind: Kind) -> AppResult<Vec<(String, u64)>> {
        let mut names: Vec<(String, u64)> = fs::read_dir(self.root.join(kind.name()))?
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                parse_name(kind, &name).map(|ms| (name, ms))
            })
            .collect();
        names.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(names)
    }

    /// Every backup on this device, newest first. Unreadable files are skipped with a warning.
    pub fn list(&self) -> AppResult<Vec<LocalBackup>> {
        let mut all = Vec::new();
        for kind in Kind::ALL {
            for (name, created_ms) in self.names(kind)? {
                let path = self.root.join(kind.name()).join(&name);
                match read_manifest(&path) {
                    Ok(manifest) => all.push(LocalBackup {
                        id: format!("{}/{name}", kind.name()),
                        kind,
                        file_name: name,
                        created_ms,
                        encrypted: manifest.is_none(),
                        app_version: manifest.as_ref().map(|m| m.app_version.clone()),
                        schema_version: manifest.as_ref().map(|m| m.schema_version),
                        size_bytes: fs::metadata(&path)?.len(),
                    }),
                    Err(e) => log::warn!("skipping backup {name}: {e}"),
                }
            }
        }
        all.sort_by_key(|b| std::cmp::Reverse(b.created_ms));
        Ok(all)
    }

    pub fn newest_ms(&self, kind: Kind) -> AppResult<Option<u64>> {
        Ok(self.names(kind)?.first().map(|(_, ms)| *ms))
    }

    pub fn auto_due(&self, now_ms: u64) -> AppResult<bool> {
        Ok(self
            .newest_ms(Kind::Auto)?
            .is_none_or(|last| now_ms.saturating_sub(last) >= AUTO_INTERVAL_MS))
    }

    /// The key new backups are encrypted with, if encryption is on.
    pub fn encryption(&self) -> AppResult<Option<KeyInfo>> {
        Ok(self.state()?.encryption().cloned())
    }

    /// Write a backup of `conn` into `work`, encrypted when encryption is on, and return the
    /// finished file. The unencrypted ZIP only ever exists inside `work`.
    pub fn write_into(
        &self,
        conn: &Connection,
        work: &WorkDir,
        app_version: &str,
    ) -> AppResult<(PathBuf, Manifest, u64, bool)> {
        let plain = work.path().join(format!("plain.{EXTENSION}"));
        let (manifest, summary) =
            write_backup(conn, work.path(), &plain, app_version, std::env::consts::OS)?;
        match self.encryption()? {
            Some(key) => {
                let sealed = work.path().join(format!("sealed.{EXTENSION}"));
                crypt::encrypt_file(&plain, &sealed, &key)?;
                fs::remove_file(&plain)?;
                let size = fs::metadata(&sealed)?.len();
                Ok((sealed, manifest, size, true))
            }
            None => Ok((plain, manifest, summary.size_bytes, false)),
        }
    }

    /// Make a backup of `conn` and keep only the newest of its kind.
    pub fn create(&self, conn: &Connection, kind: Kind, now_ms: u64) -> AppResult<LocalBackup> {
        let work = WorkDir::new(&self.root)?;
        let (tmp, manifest, size_bytes, encrypted) =
            self.write_into(conn, &work, env!("CARGO_PKG_VERSION"))?;
        let name = format!("{}-{now_ms:016}-{}.{EXTENSION}", kind.name(), new_id());
        fs::rename(&tmp, self.root.join(kind.name()).join(&name))?;
        self.prune(kind)?;
        log::info!("{} backup made: {name}", kind.name());
        Ok(LocalBackup {
            id: format!("{}/{name}", kind.name()),
            kind,
            file_name: name,
            created_ms: now_ms,
            app_version: Some(manifest.app_version),
            schema_version: Some(manifest.schema_version),
            size_bytes,
            encrypted,
        })
    }

    /// Delete all but the newest backups of a kind.
    pub fn prune(&self, kind: Kind) -> AppResult<()> {
        for (name, _) in self.names(kind)?.into_iter().skip(kind.keep()) {
            fs::remove_file(self.root.join(kind.name()).join(&name))?;
            log::info!("removed old {} backup {name}", kind.name());
        }
        Ok(())
    }

    /// The file behind a backup id from [`list`](Self::list). Refuses anything that is not
    /// exactly `<kind>/<backup file name>`, so no other file can be reached.
    pub fn path_of(&self, id: &str) -> AppResult<PathBuf> {
        let not_found = || AppError::NotFound(format!("backup “{id}”"));
        let (kind, name) = id.split_once('/').ok_or_else(not_found)?;
        let kind = Kind::ALL
            .into_iter()
            .find(|k| k.name() == kind)
            .ok_or_else(not_found)?;
        parse_name(kind, name).ok_or_else(not_found)?;
        let path = self.root.join(kind.name()).join(name);
        if !path.is_file() {
            return Err(not_found());
        }
        Ok(path)
    }

    pub fn status(&self, now_ms: u64, has_data: bool) -> AppResult<BackupStatus> {
        let state = self.state()?.clone();
        let reminder_due = has_data
            && state
                .last_export_ms
                .is_none_or(|t| now_ms.saturating_sub(t) >= REMINDER_AFTER_MS);
        Ok(BackupStatus {
            last_export_ms: state.last_export_ms,
            last_auto_ms: self.newest_ms(Kind::Auto)?,
            reminder_due,
            warning_acknowledged: state.warning_acknowledged,
            encrypted: state.encryption().is_some(),
            has_backup_password: state.key.is_some(),
            auto_enabled: state.auto_enabled,
            choice_made: state.choice_made(),
            auto_keep: AUTO_KEEP,
            safety_keep: SAFETY_KEEP,
        })
    }

    pub fn record_export(&self, now_ms: u64) -> AppResult<()> {
        let mut state = self.state()?;
        let mut next = state.clone();
        next.last_export_ms = Some(now_ms);
        self.save_state(&next)?;
        *state = next;
        Ok(())
    }

    fn update(&self, change: impl FnOnce(&mut State) -> AppResult<()>) -> AppResult<()> {
        let mut state = self.state()?;
        let mut next = state.clone();
        change(&mut next)?;
        self.save_state(&next)?;
        *state = next;
        Ok(())
    }

    /// Turn encryption on or off.
    ///
    /// - On with a password: a new backup key replaces any earlier one (older backups still
    ///   need the password they were made with).
    /// - On without a password: the backup password set earlier is used again.
    /// - Off: new backups are not encrypted; the user has accepted that, and the key is kept so
    ///   switching back on needs no new password.
    pub fn set_encryption(&self, enabled: bool, password: Option<&str>) -> AppResult<()> {
        // Argon2id runs before the state lock is taken.
        let new_key = match (enabled, password) {
            (true, Some(p)) => Some(crypt::new_key(p, self.cost)?),
            _ => None,
        };
        self.update(|s| {
            if enabled {
                if let Some(key) = new_key {
                    s.key = Some(key);
                } else if s.key.is_none() {
                    return Err(AppError::Invalid("set a backup password first".into()));
                }
                s.encrypt = true;
            } else {
                s.encrypt = false;
                s.warning_acknowledged = true;
            }
            Ok(())
        })
    }

    /// Turn the automatic daily backups on or off. On needs the encryption choice first.
    pub fn set_auto(&self, enabled: bool) -> AppResult<()> {
        self.update(|s| {
            if enabled && !s.choice_made() {
                return Err(AppError::Invalid(
                    "choose whether backups are encrypted first".into(),
                ));
            }
            s.auto_enabled = enabled;
            Ok(())
        })
    }

    pub fn auto_enabled(&self) -> AppResult<bool> {
        Ok(self.state()?.auto_enabled)
    }

    /// Refuse to export before the user has chosen encrypted or unencrypted backups.
    pub fn require_choice(&self) -> AppResult<()> {
        if self.state()?.choice_made() {
            Ok(())
        } else {
            Err(AppError::Invalid(
                "choose whether backups are encrypted first".into(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::verifier::TEST_COST;
    use crate::database::test_conn;
    use crate::error::AppError;

    const PW: &str = "backup password";

    const DAY: u64 = 24 * 60 * 60 * 1000;
    const T0: u64 = 1_800_000_000_000;

    fn store() -> (tempfile::TempDir, BackupStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = BackupStore::open_with(&dir.path().join("backups"), TEST_COST).unwrap();
        (dir, store)
    }

    #[test]
    fn names_parse_strictly() {
        let id = new_id();
        assert_eq!(
            parse_name(Kind::Auto, &format!("auto-{T0:016}-{id}.cunevabak")),
            Some(T0)
        );
        for bad in [
            format!("safety-{T0:016}-{id}.cunevabak"),
            format!("auto-{T0}-{id}.cunevabak"),
            format!("auto-{T0:016}-{id}.zip"),
            format!("auto-{T0:016}-../x.cunevabak"),
            format!("auto-{T0:016}-.cunevabak"),
        ] {
            assert_eq!(parse_name(Kind::Auto, &bad), None, "{bad}");
        }
    }

    #[test]
    fn rotation_keeps_the_newest() {
        let (_dir, store) = store();
        let conn = test_conn();
        for day in 0..9 {
            store.create(&conn, Kind::Auto, T0 + day * DAY).unwrap();
        }
        for i in 0..5 {
            store.create(&conn, Kind::Safety, T0 + i).unwrap();
        }
        let list = store.list().unwrap();
        let auto: Vec<u64> = list
            .iter()
            .filter(|b| b.kind == Kind::Auto)
            .map(|b| b.created_ms)
            .collect();
        let safety: Vec<u64> = list
            .iter()
            .filter(|b| b.kind == Kind::Safety)
            .map(|b| b.created_ms)
            .collect();
        assert_eq!(auto, (2..9).rev().map(|d| T0 + d * DAY).collect::<Vec<_>>());
        assert_eq!(safety, vec![T0 + 4, T0 + 3, T0 + 2]);
        assert!(
            list.windows(2).all(|w| w[0].created_ms >= w[1].created_ms),
            "newest first"
        );
        assert!(list.iter().all(|b| b.size_bytes > 0
            && !b.encrypted
            && b.app_version.as_deref() == Some(env!("CARGO_PKG_VERSION"))));
    }

    #[test]
    fn auto_backup_is_due_once_a_day() {
        let (_dir, store) = store();
        assert!(store.auto_due(T0).unwrap(), "none yet");
        store.create(&test_conn(), Kind::Auto, T0).unwrap();
        assert!(!store.auto_due(T0 + DAY - 1).unwrap());
        assert!(store.auto_due(T0 + DAY).unwrap());
    }

    #[test]
    fn path_of_refuses_other_files() {
        let (dir, store) = store();
        let made = store.create(&test_conn(), Kind::Safety, T0).unwrap();
        assert!(store.path_of(&made.id).unwrap().is_file());
        fs::write(dir.path().join("backups").join(STATE_FILE), b"{}").unwrap();
        for bad in [
            "state.json",
            "auto/../state.json",
            "../access.json",
            "safety/state.json",
            &format!("auto/{}", made.file_name),
            "",
        ] {
            assert!(store.path_of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reminder_and_warning_state_persist() {
        let (dir, store) = store();
        let s = store.status(T0, false).unwrap();
        assert!(!s.reminder_due, "nothing to back up yet");
        assert!(
            store.status(T0, true).unwrap().reminder_due,
            "never exported"
        );
        store.record_export(T0).unwrap();
        assert!(!store.status(T0 + 29 * DAY, true).unwrap().reminder_due);
        assert!(store.status(T0 + 30 * DAY, true).unwrap().reminder_due);
        store.set_encryption(false, None).unwrap();

        let again = BackupStore::open(&dir.path().join("backups")).unwrap();
        let s = again.status(T0, true).unwrap();
        assert_eq!(s.last_export_ms, Some(T0));
        assert!(s.warning_acknowledged && s.choice_made && !s.encrypted);
    }

    #[test]
    fn exports_and_automatic_backups_wait_for_the_choice() {
        let (_dir, store) = store();
        let s = store.status(T0, true).unwrap();
        assert!(!s.choice_made && !s.auto_enabled && !s.encrypted && !s.has_backup_password);
        assert!(store.require_choice().is_err());
        assert!(store.set_auto(true).is_err(), "auto needs the choice first");
        assert!(
            store.set_encryption(true, None).is_err(),
            "encryption needs a password the first time"
        );
        assert!(store.set_encryption(true, Some("short")).is_err());
        assert!(
            !store.status(T0, true).unwrap().choice_made,
            "nothing changed"
        );

        store.set_encryption(true, Some(PW)).unwrap();
        store.require_choice().unwrap();
        store.set_auto(true).unwrap();
        let s = store.status(T0, true).unwrap();
        assert!(s.choice_made && s.auto_enabled && s.encrypted && s.has_backup_password);
        assert!(!s.warning_acknowledged);
    }

    #[test]
    fn the_switch_keeps_the_password_and_only_the_public_key_is_saved() {
        let (dir, store) = store();
        store.set_encryption(true, Some(PW)).unwrap();
        let key = store.encryption().unwrap().unwrap();
        let state = fs::read_to_string(dir.path().join("backups").join(STATE_FILE)).unwrap();
        assert!(!state.contains(PW), "the password is never saved");

        store.set_encryption(false, None).unwrap();
        assert_eq!(store.encryption().unwrap(), None);
        let s = store.status(T0, true).unwrap();
        assert!(!s.encrypted && s.has_backup_password && s.warning_acknowledged);

        store.set_encryption(true, None).unwrap();
        assert_eq!(
            store.encryption().unwrap(),
            Some(key.clone()),
            "same key again"
        );

        store
            .set_encryption(true, Some("another password"))
            .unwrap();
        assert_ne!(
            store.encryption().unwrap(),
            Some(key),
            "a new password, a new key"
        );

        let again = BackupStore::open_with(&dir.path().join("backups"), TEST_COST).unwrap();
        assert!(again.status(T0, true).unwrap().encrypted, "persisted");
    }

    #[test]
    fn kept_backups_follow_the_switch() {
        let (_dir, store) = store();
        let conn = test_conn();
        store.set_encryption(false, None).unwrap();
        let plain = store.create(&conn, Kind::Auto, T0).unwrap();
        store.set_encryption(true, Some(PW)).unwrap();
        let sealed = store.create(&conn, Kind::Safety, T0 + 1).unwrap();
        assert!(!plain.encrypted && sealed.encrypted);

        let list = store.list().unwrap();
        let listed = list.iter().find(|b| b.id == sealed.id).unwrap();
        assert!(listed.encrypted && listed.app_version.is_none());
        assert!(crypt::file_is_encrypted(&store.path_of(&sealed.id).unwrap()).unwrap());

        let path = store.path_of(&sealed.id).unwrap();
        let needs = super::super::stage(&mut File::open(&path).unwrap(), store.root(), None);
        assert!(matches!(needs, Err(AppError::BackupPasswordNeeded)));
        let wrong = super::super::stage(
            &mut File::open(&path).unwrap(),
            store.root(),
            Some("nope nope"),
        );
        assert!(matches!(wrong, Err(AppError::WrongBackupPassword)));
        let staged =
            super::super::stage(&mut File::open(&path).unwrap(), store.root(), Some(PW)).unwrap();
        assert!(staged.summary.encrypted);
        assert_eq!(staged.summary.size_bytes, sealed.size_bytes);
    }

    #[test]
    fn leftover_work_folders_are_removed() {
        let (dir, store) = store();
        let work = WorkDir::new(store.root()).unwrap();
        let path = work.path().to_path_buf();
        std::mem::forget(work);
        assert!(path.exists());
        BackupStore::open(&dir.path().join("backups")).unwrap();
        assert!(!path.exists());
    }
}
