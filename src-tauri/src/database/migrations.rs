//! Forward-only schema migrations tracked with `PRAGMA user_version`.
//!
//! Each migration is a numbered SQL file in `src-tauri/migrations/`, compiled
//! into the binary. Every migration runs in its own transaction together with
//! the version bump, so a failure leaves the database at the previous version.

use rusqlite::Connection;

use crate::error::AppResult;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "init",
    sql: include_str!("../../migrations/0001_init.sql"),
}];

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map_or(0, |m| m.version)
}

pub fn current_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
}

/// Apply all pending migrations. Returns the versions that were applied.
pub fn migrate(conn: &mut Connection) -> AppResult<Vec<i64>> {
    let mut applied = Vec::new();
    let current = current_version(conn)?;
    if current > latest_version() {
        return Err(crate::error::AppError::Invalid(format!(
            "database schema version {current} is newer than this build supports ({})",
            latest_version()
        )));
    }
    for migration in MIGRATIONS.iter().filter(|m| m.version > current) {
        let tx = conn.transaction()?;
        tx.execute_batch(migration.sql)?;
        // PRAGMA does not accept bound parameters; the value is a compile-time integer.
        tx.pragma_update(None, "user_version", migration.version)?;
        tx.commit()?;
        log::info!(
            "applied migration {:04}_{}",
            migration.version,
            migration.name
        );
        applied.push(migration.version);
    }
    Ok(applied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_strictly_increasing() {
        let mut prev = 0;
        for m in MIGRATIONS {
            assert!(m.version > prev, "migration {} out of order", m.name);
            prev = m.version;
        }
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut conn = Connection::open_in_memory().unwrap();
        let first = migrate(&mut conn).unwrap();
        assert_eq!(first, vec![1]);
        assert_eq!(current_version(&conn).unwrap(), latest_version());
        let second = migrate(&mut conn).unwrap();
        assert!(second.is_empty());
    }

    #[test]
    fn rejects_newer_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();
        assert!(migrate(&mut conn).is_err());
    }

    #[test]
    fn creates_expected_tables() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        for table in [
            "meta",
            "settings",
            "currencies",
            "exchange_rates",
            "accounts",
            "category_groups",
            "categories",
            "payees",
            "tags",
            "transaction_tags",
            "transactions",
            "budget_months",
            "rules",
            "schedules",
            "import_batches",
            "audit_log",
            "ledger_edits",
        ] {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "missing table {table}");
        }
        let objects = |kind: &str| -> i64 {
            conn.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = ?1",
                [kind],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(objects("view"), 1, "ledger_violations");
        assert_eq!(objects("trigger"), 7);
        let currencies: i64 = conn
            .query_row("SELECT count(*) FROM currencies", [], |r| r.get(0))
            .unwrap();
        assert!(currencies > 150);
        // Starter tables are gone.
        for gone in ["demo_state", "notes", "activity_log"] {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name = ?1",
                    [gone],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 0, "{gone} should not exist");
        }
    }

    #[test]
    fn schema_passes_integrity_and_foreign_key_checks() {
        let conn = crate::database::test_conn();
        let ok: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ok, "ok");
        let fk_problems: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(fk_problems, 0);
    }
}
