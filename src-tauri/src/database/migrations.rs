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
    /// Run with foreign keys off, for a migration that rebuilds a referenced table (SQLite's
    /// 12-step `ALTER TABLE` procedure). `PRAGMA foreign_key_check` must pass before commit.
    pub rebuilds_tables: bool,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "init",
        sql: include_str!("../../migrations/0001_init.sql"),
        rebuilds_tables: false,
    },
    Migration {
        version: 2,
        name: "import",
        sql: include_str!("../../migrations/0002_import.sql"),
        rebuilds_tables: true,
    },
    Migration {
        version: 3,
        name: "fx_transfers",
        sql: include_str!("../../migrations/0003_fx_transfers.sql"),
        rebuilds_tables: false,
    },
    Migration {
        version: 4,
        name: "monthly_budget",
        sql: include_str!("../../migrations/0004_monthly_budget.sql"),
        rebuilds_tables: false,
    },
];

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map_or(0, |m| m.version)
}

/// One migration and its version bump in one transaction.
fn apply(conn: &mut Connection, migration: &Migration) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(migration.sql)?;
    if migration.rebuilds_tables {
        let broken: i64 =
            tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })?;
        if broken > 0 {
            return Err(crate::error::AppError::Invalid(format!(
                "migration {:04}_{} would break {broken} reference(s)",
                migration.version, migration.name
            )));
        }
    }
    // PRAGMA does not accept bound parameters; the value is a compile-time integer.
    tx.pragma_update(None, "user_version", migration.version)?;
    tx.commit()?;
    Ok(())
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
        // `foreign_keys` cannot change inside a transaction, so it is switched around it.
        let keys_on: bool = conn.pragma_query_value(None, "foreign_keys", |r| r.get(0))?;
        let switch = migration.rebuilds_tables && keys_on;
        if switch {
            conn.pragma_update(None, "foreign_keys", "OFF")?;
        }
        let result = apply(conn, migration);
        if switch {
            conn.pragma_update(None, "foreign_keys", "ON")?;
        }
        result?;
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
        assert_eq!(first, vec![1, 2, 3, 4]);
        assert_eq!(current_version(&conn).unwrap(), latest_version());
        let second = migrate(&mut conn).unwrap();
        assert!(second.is_empty());
    }

    /// Migration 2 rebuilds `import_batches`. With foreign keys on, dropping the old table
    /// would null `transactions.import_batch_id`, and for a transfer row the ledger trigger
    /// would abort. The runner switches keys off, so links on plain and transfer rows survive.
    #[test]
    fn migration_2_keeps_import_links() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        let tx = conn.transaction().unwrap();
        tx.execute_batch(MIGRATIONS[0].sql).unwrap();
        tx.pragma_update(None, "user_version", 1).unwrap();
        tx.commit().unwrap();
        let a = "00000000-0000-7000-8000-00000000000a";
        let b = "00000000-0000-7000-8000-00000000000b";
        let batch = "00000000-0000-7000-8000-0000000000ba";
        let pair = "00000000-0000-7000-8000-0000000000aa";
        conn.execute_batch(&format!(
            "INSERT INTO accounts (id, name, type, currency, opening_date)
                  VALUES ('{a}', 'A', 'checking', 'INR', '2026-01-01'),
                         ('{b}', 'B', 'cash', 'INR', '2026-01-01');
             INSERT INTO import_batches (id, account_id, source, row_count)
                  VALUES ('{batch}', '{a}', 'ofx', 3);
             INSERT INTO transactions (id, account_id, date, amount, import_batch_id)
                  VALUES ('00000000-0000-7000-8000-000000000001', '{a}', '2026-01-02', -500, '{batch}');
             INSERT INTO ledger_edits (group_id) VALUES ('{pair}');
             INSERT INTO transactions (id, account_id, date, amount, transfer_id, import_batch_id)
                  VALUES ('00000000-0000-7000-8000-000000000002', '{a}', '2026-01-03', -700, '{pair}', '{batch}'),
                         ('00000000-0000-7000-8000-000000000003', '{b}', '2026-01-03', 700, '{pair}', '{batch}');
             DELETE FROM ledger_edits;"
        ))
        .unwrap();

        assert_eq!(migrate(&mut conn).unwrap(), vec![2, 3, 4]);
        let linked: i64 = conn
            .query_row(
                "SELECT count(*) FROM transactions WHERE import_batch_id = ?1",
                [batch],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(linked, 3);
        let keys_on: bool = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert!(keys_on, "foreign keys are switched back on");
        let fk_problems: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(fk_problems, 0);
        // The new formats are accepted; anything else is not.
        conn.execute(
            "INSERT INTO import_batches (id, account_id, source) VALUES (?1, ?2, 'camt053')",
            ["00000000-0000-7000-8000-0000000000bb", a],
        )
        .unwrap();
        assert!(
            conn.execute(
                "INSERT INTO import_batches (id, account_id, source) VALUES (?1, ?2, 'xls')",
                ["00000000-0000-7000-8000-0000000000bc", a],
            )
            .is_err()
        );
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
            "monthly_budget",
            "rules",
            "schedules",
            "import_batches",
            "import_mappings",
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
