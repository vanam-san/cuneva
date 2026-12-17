//! Local SQLite database: one connection shared behind a mutex.

pub mod migrations;
pub mod repo;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

pub const DB_FILE_NAME: &str = "cuneva.db";
/// Suffix of the data file while a restore swaps a backup in (`cuneva.db.restore-old`).
pub const RESTORE_ASIDE: &str = ".restore-old";

pub struct Database {
    path: PathBuf,
    conn: Mutex<Connection>,
}

impl Database {
    /// Open (or create) the database file, apply pending migrations and, on a new file,
    /// write the first-run seed.
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        recover_interrupted_restore(path)?;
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
            path: path.to_path_buf(),
            conn: Mutex::new(conn),
        })
    }

    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Invalid("database lock poisoned".into()))
    }

    /// Replace the data file with `staged` (a validated backup on the same file system) while
    /// holding the connection lock:
    ///
    /// 1. fold the WAL into the data file and close the connection;
    /// 2. rename the data file to `cuneva.db.restore-old`, then `staged` to `cuneva.db`;
    /// 3. open it, apply pending migrations and run `check`;
    /// 4. on success delete the old file; on any failure put the old file back and reopen it.
    pub fn replace_with(
        &self,
        staged: &Path,
        check: impl FnOnce(&Connection) -> AppResult<()>,
    ) -> AppResult<()> {
        let mut guard = self.conn()?;
        guard.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        let old = std::mem::replace(&mut *guard, Connection::open_in_memory()?);
        if let Err((conn, e)) = old.close() {
            *guard = conn;
            return Err(e.into());
        }

        let aside = with_suffix(&self.path, RESTORE_ASIDE);
        let swapped = (|| -> AppResult<Connection> {
            remove_with_sidecars(&aside)?;
            std::fs::rename(&self.path, &aside)?;
            move_sidecars(&self.path, &aside)?;
            std::fs::rename(staged, &self.path)?;
            let mut conn = Connection::open(&self.path)?;
            configure(&conn)?;
            prepare(&mut conn, std::env::consts::OS)?;
            check(&conn)?;
            Ok(conn)
        })();

        match swapped {
            Ok(conn) => {
                *guard = conn;
                if let Err(e) = remove_with_sidecars(&aside) {
                    log::warn!("could not remove the replaced data file: {e}");
                }
                log::info!("data file replaced from a backup");
                Ok(())
            }
            Err(e) => {
                log::error!("restore failed, putting the previous data back: {e}");
                if aside.exists() {
                    remove_with_sidecars(&self.path)?;
                    std::fs::rename(&aside, &self.path)?;
                    move_sidecars(&aside, &self.path)?;
                }
                let conn = Connection::open(&self.path)?;
                configure(&conn)?;
                *guard = conn;
                Err(e)
            }
        }
    }
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut name = p.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Remove a data file and its `-wal`, `-shm` and `-journal` files; missing files are fine.
fn remove_with_sidecars(path: &Path) -> std::io::Result<()> {
    let all =
        std::iter::once(path.to_path_buf()).chain(SIDECARS.iter().map(|s| with_suffix(path, s)));
    for p in all {
        match std::fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

fn move_sidecars(from: &Path, to: &Path) -> std::io::Result<()> {
    for s in SIDECARS {
        let side = with_suffix(from, s);
        if side.exists() {
            std::fs::rename(&side, with_suffix(to, s))?;
        }
    }
    Ok(())
}

/// A restore interrupted between its two renames leaves only `cuneva.db.restore-old`: move it
/// back. If both files exist, the restored file is already complete (it was validated before
/// the swap), so it is kept and the old one is set aside with a time stamp, not deleted.
fn recover_interrupted_restore(path: &Path) -> AppResult<()> {
    let aside = with_suffix(path, RESTORE_ASIDE);
    if !aside.exists() {
        return Ok(());
    }
    if path.exists() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let kept = with_suffix(&aside, &format!("-{stamp}"));
        std::fs::rename(&aside, &kept)?;
        move_sidecars(&aside, &kept)?;
        log::warn!(
            "a restore did not finish cleaning up; the previous data is kept at {}",
            kept.display()
        );
    } else {
        std::fs::rename(&aside, path)?;
        move_sidecars(&aside, path)?;
        log::warn!("a restore was interrupted; the previous data was put back");
    }
    Ok(())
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

pub(crate) fn configure(conn: &Connection) -> rusqlite::Result<()> {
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
