use serde::{Serialize, Serializer};

/// Error type returned by every command. It is serialized to the frontend as a
/// plain message string, so no internal types leak across the IPC boundary.
#[derive(Debug)]
pub enum AppError {
    Database(rusqlite::Error),
    Io(std::io::Error),
    Tauri(tauri::Error),
    /// Input rejected before it reached the database or file system.
    Invalid(String),
    NotFound(String),
    /// The database refused the change: a constraint, a reference still in use, or an
    /// unbalanced split or transfer.
    Conflict(String),
    /// The app is locked (or not set up yet): unlock before reaching the data.
    Locked,
    /// The admin password did not match.
    WrongPassword,
    /// Too many wrong passwords: no password is checked for this many seconds.
    RetryLater(u64),
    /// A file that is not a Cuneva backup, or is damaged. The detail is for the log and tests;
    /// the user sees one plain sentence.
    NotABackup(String),
    /// The backup file is encrypted and no backup password was given.
    BackupPasswordNeeded,
    /// The backup password does not open this backup.
    WrongBackupPassword,
}

/// Message prefixes the frontend recognises (`src/services/access.ts`). Keep them in sync.
pub const LOCKED_PREFIX: &str = "locked:";
pub const WRONG_PASSWORD_PREFIX: &str = "wrong password:";
pub const RETRY_LATER_PREFIX: &str = "retry later:";
pub const BACKUP_PASSWORD_NEEDED_PREFIX: &str = "backup password needed:";
pub const WRONG_BACKUP_PASSWORD_PREFIX: &str = "wrong backup password:";

pub type AppResult<T> = Result<T, AppError>;

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(e) => write!(f, "database error: {e}"),
            Self::Io(e) => write!(f, "file system error: {e}"),
            Self::Tauri(e) => write!(f, "runtime error: {e}"),
            Self::Invalid(m) => write!(f, "invalid input: {m}"),
            Self::NotFound(m) => write!(f, "not found: {m}"),
            Self::Conflict(m) => write!(f, "not saved: {m}"),
            Self::Locked => write!(f, "{LOCKED_PREFIX} unlock Cuneva to continue"),
            Self::WrongPassword => {
                write!(f, "{WRONG_PASSWORD_PREFIX} that is not the admin password")
            }
            Self::RetryLater(s) => write!(
                f,
                "{RETRY_LATER_PREFIX} too many wrong passwords; try again in {s} s"
            ),
            Self::NotABackup(_) => write!(
                f,
                "invalid input: this file is not a Cuneva backup, or it is damaged"
            ),
            Self::BackupPasswordNeeded => write!(
                f,
                "{BACKUP_PASSWORD_NEEDED_PREFIX} this backup is encrypted; enter its backup password"
            ),
            Self::WrongBackupPassword => write!(
                f,
                "{WRONG_BACKUP_PASSWORD_PREFIX} that is not the password this backup was made with"
            ),
        }
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        if let rusqlite::Error::SqliteFailure(ref failure, ref message) = e
            && failure.code == rusqlite::ErrorCode::ConstraintViolation
        {
            return Self::Conflict(constraint_message(
                failure.extended_code.get(),
                message.as_deref(),
            ));
        }
        Self::Database(e)
    }
}

/// A readable message for a constraint failure. Trigger messages (`ledger: …`) are written
/// for people already; SQLite's own messages get a plain-language version.
fn constraint_message(extended_code: i32, message: Option<&str>) -> String {
    let raw = message.unwrap_or("constraint failed");
    match extended_code {
        rusqlite::ffi::SQLITE_CONSTRAINT_TRIGGER => raw.to_string(),
        rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY => {
            "it refers to something that does not exist, or it is still in use".into()
        }
        rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE | rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY => {
            "an item with that name already exists".into()
        }
        rusqlite::ffi::SQLITE_CONSTRAINT_CHECK | rusqlite::ffi::SQLITE_CONSTRAINT_NOTNULL => {
            format!("a value is out of range ({raw})")
        }
        _ => raw.to_string(),
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        Self::Tauri(e)
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
