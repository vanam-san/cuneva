//! Local SQLite database: one connection shared behind a mutex.

pub mod migrations;
pub mod repo;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

pub const DB_FILE_NAME: &str = "cuneva.db";

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Open (or create) the database file, apply pending migrations and, on a new file,
    /// write the first-run seed.
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        configure(&conn)?;
        if is_pre_release_schema(&conn)? {
            drop(conn);
            let moved = move_aside(path)?;
            log::warn!(
                "moved a development database with the pre-release schema to {}",
                moved.display()
            );
            conn = Connection::open(path)?;
            configure(&conn)?;
        }
        prepare(&mut conn, std::env::consts::OS)?;
        log::info!(
            "database ready at {} (schema v{})",
            path.display(),
            migrations::current_version(&conn)?
        );
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Invalid("database lock poisoned".into()))
    }
}

/// Migrate a configured connection, seed a new data file and check the ledger.
pub fn prepare(conn: &mut Connection, platform: &str) -> AppResult<()> {
    let applied = migrations::migrate(conn)?;
    if !applied.is_empty() {
        log::info!("applied {} migration(s)", applied.len());
    }
    if repo::meta::ensure_first_run(conn, platform)? {
        log::info!("new data file: seeded defaults");
    }
    // Writes are checked as they happen; this only reports a file damaged outside the app.
    let problems = repo::transactions::violations(conn)?;
    if let Some((group, problem)) = problems.first() {
        log::warn!(
            "ledger check: {} unbalanced split(s) or transfer(s), first {problem} in {group}",
            problems.len()
        );
    }
    Ok(())
}

fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // WAL keeps reads fast while a write is in progress; fall back silently
    // on file systems that do not support it.
    let mode: String = conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") && !mode.eq_ignore_ascii_case("memory") {
        log::warn!("SQLite journal_mode is {mode}, not WAL");
    }
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

/// A file made by a pre-release development build (Phase 1): schema version 1 with the
/// starter's `demo_state` table instead of the ledger. No released build wrote this layout.
fn is_pre_release_schema(conn: &Connection) -> AppResult<bool> {
    if migrations::current_version(conn)? != 1 {
        return Ok(false);
    }
    let demo: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'demo_state'",
        [],
        |r| r.get(0),
    )?;
    Ok(demo > 0)
}

/// Rename the database (and any `-wal` / `-shm` files) to `<name>.phase1-<unix time>`.
fn move_aside(path: &Path) -> AppResult<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let with_suffix = |p: &Path, suffix: &str| {
        let mut name = p.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };
    let target = with_suffix(path, &format!(".phase1-{stamp}"));
    std::fs::rename(path, &target)?;
    for extra in ["-wal", "-shm"] {
        let side = with_suffix(path, extra);
        if side.exists() {
            std::fs::rename(&side, with_suffix(&target, extra))?;
        }
    }
    Ok(target)
}

/// A migrated and seeded in-memory database with foreign keys on, for tests.
#[cfg(test)]
pub(crate) fn test_conn() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    configure(&conn).unwrap();
    prepare(&mut conn, "test").unwrap();
    conn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::transactions::tests::{account, plain};

    #[test]
    fn data_survives_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join(DB_FILE_NAME);
        let (db_id, tx_id) = {
            let db = Database::open(&path).unwrap();
            let mut conn = db.conn().unwrap();
            repo::kv_set(&conn, repo::Namespace::Settings, "k", "v").unwrap();
            let acc = account(&conn, "Cash", "INR", true);
            let t =
                repo::transactions::create(&mut conn, &plain(&acc, "2026-03-01", -12_345)).unwrap();
            (repo::meta::info(&conn).unwrap().db_id, t.id)
        };
        let db = Database::open(&path).unwrap();
        let conn = db.conn().unwrap();
        assert_eq!(
            repo::kv_all(&conn, repo::Namespace::Settings).unwrap()[0].value,
            "v"
        );
        assert_eq!(
            migrations::current_version(&conn).unwrap(),
            migrations::latest_version()
        );
        assert_eq!(
            repo::meta::info(&conn).unwrap().db_id,
            db_id,
            "same file, same id"
        );
        assert_eq!(
            repo::transactions::get(&conn, &tx_id)
                .unwrap()
                .amount
                .minor(),
            -12_345
        );
        let groups: i64 = conn
            .query_row("SELECT count(*) FROM category_groups", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            groups as usize,
            repo::categories::tree(&conn).unwrap().len()
        );
        assert!(repo::transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn pre_release_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DB_FILE_NAME);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE demo_state (key TEXT PRIMARY KEY, value TEXT);
                 INSERT INTO demo_state VALUES ('a', 'b');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        }
        let db = Database::open(&path).unwrap();
        let conn = db.conn().unwrap();
        assert!(
            repo::meta::info(&conn).is_ok(),
            "a fresh ledger was created"
        );
        let moved: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| {
                n.starts_with("cuneva.db.phase1-") && !n.ends_with("-wal") && !n.ends_with("-shm")
            })
            .collect();
        assert_eq!(moved.len(), 1, "old file kept: {moved:?}");
        let old = Connection::open(dir.path().join(&moved[0])).unwrap();
        let value: String = old
            .query_row("SELECT value FROM demo_state", [], |r| r.get(0))
            .unwrap();
        assert_eq!(value, "b", "old data is intact");
    }
}
