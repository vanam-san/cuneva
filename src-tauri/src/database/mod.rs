//! Local SQLite database: one connection shared behind a mutex.

pub mod migrations;
pub mod repo;
pub mod seed;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

pub const DB_FILE_NAME: &str = "uitemplate.db";

pub struct Database {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Database {
    /// Open (or create) the database file and apply pending migrations.
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        configure(&conn)?;
        let applied = migrations::migrate(&mut conn)?;
        log::info!(
            "database ready at {} (schema v{}, {} migration(s) applied)",
            path.display(),
            migrations::current_version(&conn)?,
            applied.len()
        );
        Ok(Self {
            conn: Mutex::new(conn),
            path: path.to_owned(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Invalid("database lock poisoned".into()))
    }
}

fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // WAL keeps reads fast while a write is in progress; fall back silently
    // on file systems that do not support it.
    let mode: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        log::warn!("SQLite journal_mode is {mode}, not WAL");
    }
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NoteInput;

    #[test]
    fn data_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join(DB_FILE_NAME);
        let id = {
            let db = Database::open(&path).unwrap();
            let conn = db.conn().unwrap();
            repo::kv_set(&conn, repo::Namespace::Demo, "k", "v").unwrap();
            repo::note_create(
                &conn,
                &NoteInput {
                    title: "persist me".into(),
                    body: String::new(),
                    pinned: false,
                },
            )
            .unwrap()
            .id
        };
        let db = Database::open(&path).unwrap();
        let conn = db.conn().unwrap();
        assert_eq!(repo::note_get(&conn, id).unwrap().title, "persist me");
        assert_eq!(
            repo::kv_all(&conn, repo::Namespace::Demo).unwrap()[0].value,
            "v"
        );
        // Reopening must not re-run the seed.
        assert_eq!(
            repo::notes_list(&conn, None).unwrap().len(),
            seed::demo_note_count() + 1
        );
    }
}
