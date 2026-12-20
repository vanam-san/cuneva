//! `access.json`: the device-local access file. It holds the password verifier (if the owner set a
//! password), the failed-try counter and the auto-lock settings. It never goes into the data file
//! or a backup.
//!
//! Every write goes to `access.json.tmp`, is flushed to disk and then renamed over the old file.
//! A rename within one directory is atomic, so after a crash or power cut the file holds either
//! the old or the new contents, never a mix.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const ACCESS_FILE_NAME: &str = "access.json";
const FORMAT: &str = "cuneva-access";
const FORMAT_VERSION: u32 = 1;

/// Idle minutes the auto-lock accepts (0 = off).
pub const MAX_IDLE_MINUTES: u32 = 240;
/// Longest background grace period, in seconds.
pub const MAX_GRACE_SECONDS: u32 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoLock {
    /// Lock after this many minutes without activity; 0 turns the idle lock off.
    pub idle_minutes: u32,
    /// Lock when the app goes to the background.
    pub lock_on_background: bool,
    /// How long the app may stay in the background before it locks.
    pub background_grace_seconds: u32,
}

impl Default for AutoLock {
    /// PROJECT_SHEET D11: 5 minutes idle; background lock on after 30 s.
    fn default() -> Self {
        Self {
            idle_minutes: 5,
            lock_on_background: true,
            background_grace_seconds: 30,
        }
    }
}

impl AutoLock {
    pub fn check(&self) -> AppResult<()> {
        if self.idle_minutes > MAX_IDLE_MINUTES {
            return Err(AppError::Invalid(format!(
                "auto-lock can wait at most {MAX_IDLE_MINUTES} minutes"
            )));
        }
        if self.background_grace_seconds > MAX_GRACE_SECONDS {
            return Err(AppError::Invalid(format!(
                "the background grace period can be at most {MAX_GRACE_SECONDS} seconds"
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessFile {
    pub format: String,
    pub format_version: u32,
    /// Argon2id PHC string, or `None` when the owner chose to use Cuneva without a password
    /// (PROJECT_SHEET D26).
    #[serde(default)]
    pub verifier: Option<String>,
    /// Wrong passwords since the last right one.
    #[serde(default)]
    pub failed_attempts: u32,
    /// Unix time in milliseconds before which no password is checked.
    #[serde(default)]
    pub retry_after_ms: u64,
    #[serde(default)]
    pub auto_lock: AutoLock,
}

impl AccessFile {
    pub fn new(verifier: Option<String>) -> Self {
        Self {
            format: FORMAT.into(),
            format_version: FORMAT_VERSION,
            verifier,
            failed_attempts: 0,
            retry_after_ms: 0,
            auto_lock: AutoLock::default(),
        }
    }
}

/// What reading the access file found.
#[derive(Debug)]
pub enum Loaded {
    Missing,
    Ok(AccessFile),
    /// The file could not be used; it was renamed to this path so setup can run again.
    MovedAside(PathBuf),
}

fn tmp_path(path: &Path) -> PathBuf {
    with_suffix(path, ".tmp")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Read the access file. A leftover temporary file from an interrupted write is removed. A
/// damaged or unknown file is moved aside to `access.json.damaged-<unix ms>`.
pub fn load(path: &Path, now_ms: u64) -> AppResult<Loaded> {
    let tmp = tmp_path(path);
    if tmp.exists() {
        log::warn!(
            "removing an unfinished access file write: {}",
            tmp.display()
        );
        if tmp.is_dir() {
            fs::remove_dir_all(&tmp)?;
        } else {
            fs::remove_file(&tmp)?;
        }
    }
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(e) => return Err(e.into()),
    };
    match parse(&bytes) {
        Some(file) => Ok(Loaded::Ok(file)),
        None => {
            let aside = with_suffix(path, &format!(".damaged-{now_ms}"));
            fs::rename(path, &aside)?;
            log::warn!(
                "the access file was unreadable; moved it to {}",
                aside.display()
            );
            Ok(Loaded::MovedAside(aside))
        }
    }
}

fn parse(bytes: &[u8]) -> Option<AccessFile> {
    let file: AccessFile = serde_json::from_slice(bytes).ok()?;
    if file.format != FORMAT || file.format_version != FORMAT_VERSION {
        return None;
    }
    // A missing verifier means "no password"; an empty one is damage.
    if file.verifier.as_deref() == Some("") || file.auto_lock.check().is_err() {
        return None;
    }
    Some(file)
}

/// Write the access file atomically: temporary file → flush → rename.
pub fn save(path: &Path, file: &AccessFile) -> AppResult<()> {
    let json = serde_json::to_vec_pretty(file)
        .map_err(|e| AppError::Invalid(format!("access file encoding: {e}")))?;
    write_atomically(path, &json)
}

pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = tmp_path(path);
    {
        let mut out = File::create(&tmp)?;
        out.write_all(bytes)?;
        out.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    // Make the rename itself durable. Directories cannot be opened this way on every
    // platform, so a failure here is not an error.
    if let Some(dir) = path.parent()
        && let Ok(d) = File::open(dir)
    {
        let _ = d.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> AccessFile {
        AccessFile::new(Some("$argon2id$v=19$m=64,t=1,p=1$c2FsdA$aGFzaA".into()))
    }

    #[test]
    fn a_file_written_by_1_3_0_still_loads_with_its_password() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ACCESS_FILE_NAME);
        fs::write(
            &path,
            br#"{"format":"cuneva-access","format_version":1,"verifier":"$argon2id$v=19$m=64,t=1,p=1$c2FsdA$aGFzaA","failed_attempts":2,"retry_after_ms":0,"auto_lock":{"idleMinutes":5,"lockOnBackground":true,"backgroundGraceSeconds":30}}"#,
        )
        .unwrap();
        match load(&path, 1).unwrap() {
            Loaded::Ok(read) => {
                assert_eq!(read.verifier, sample().verifier);
                assert_eq!(read.failed_attempts, 2);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_file_without_a_password_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ACCESS_FILE_NAME);
        let open = AccessFile::new(None);
        save(&path, &open).unwrap();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("\"verifier\": null")
        );
        match load(&path, 1).unwrap() {
            Loaded::Ok(read) => assert_eq!(read, open),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ACCESS_FILE_NAME);
        assert!(matches!(load(&path, 1).unwrap(), Loaded::Missing));
        let mut file = sample();
        file.failed_attempts = 6;
        file.retry_after_ms = 123;
        save(&path, &file).unwrap();
        match load(&path, 1).unwrap() {
            Loaded::Ok(read) => assert_eq!(read, file),
            other => panic!("{other:?}"),
        }
        assert!(!tmp_path(&path).exists());
    }

    #[test]
    fn a_leftover_temporary_file_is_ignored_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ACCESS_FILE_NAME);
        save(&path, &sample()).unwrap();
        // A crash after writing half of the next version, before the rename.
        fs::write(tmp_path(&path), b"{\"format\":\"cuneva-acc").unwrap();
        match load(&path, 1).unwrap() {
            Loaded::Ok(read) => assert_eq!(read, sample()),
            other => panic!("{other:?}"),
        }
        assert!(!tmp_path(&path).exists());
    }

    #[test]
    fn a_failed_write_leaves_the_old_file_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ACCESS_FILE_NAME);
        save(&path, &sample()).unwrap();
        // Block the temporary file: creating it fails, as a full disk would.
        fs::create_dir(tmp_path(&path)).unwrap();
        let mut changed = sample();
        changed.verifier = Some("$argon2id$other".into());
        assert!(save(&path, &changed).is_err());
        match load(&path, 1).unwrap() {
            Loaded::Ok(read) => assert_eq!(read, sample()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_damaged_or_foreign_file_is_moved_aside() {
        for contents in [
            &b"not json"[..],
            br#"{"format":"other","format_version":1,"verifier":"x"}"#,
            br#"{"format":"cuneva-access","format_version":2,"verifier":"x"}"#,
            br#"{"format":"cuneva-access","format_version":1,"verifier":""}"#,
            b"",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(ACCESS_FILE_NAME);
            fs::write(&path, contents).unwrap();
            match load(&path, 42).unwrap() {
                Loaded::MovedAside(aside) => {
                    assert!(aside.ends_with("access.json.damaged-42"));
                    assert_eq!(fs::read(&aside).unwrap(), contents);
                }
                other => panic!("{other:?}"),
            }
            assert!(!path.exists());
        }
    }

    #[test]
    fn auto_lock_limits() {
        AutoLock::default().check().unwrap();
        let off = AutoLock {
            idle_minutes: 0,
            lock_on_background: false,
            background_grace_seconds: 0,
        };
        off.check().unwrap();
        assert!(
            AutoLock {
                idle_minutes: MAX_IDLE_MINUTES + 1,
                ..off
            }
            .check()
            .is_err()
        );
        assert!(
            AutoLock {
                background_grace_seconds: MAX_GRACE_SECONDS + 1,
                ..off
            }
            .check()
            .is_err()
        );
    }
}
