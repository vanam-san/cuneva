//! Queries. Every value is bound as a parameter; table names and SQL fragments come only
//! from fixed strings in this module tree, never from caller-provided text.
//!
//! Each entity has its own module. Writes that touch more than one row run in one
//! transaction, so a failure leaves nothing half-written.

pub mod accounts;
pub mod balances;
pub mod budget;
pub mod categories;
pub mod currencies;
pub mod insights;
pub mod meta;
pub mod payees;
pub mod reports;
pub mod rules;
pub mod schedules;
pub mod tags;
pub mod transactions;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::models::KvEntry;

/// SQL expression for "now" as an ISO-8601 UTC timestamp, matching the column defaults.
pub(crate) const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

/// Run `f` in a transaction; commit on success, roll back on any error.
pub(crate) fn in_tx<T>(
    conn: &mut Connection,
    f: impl FnOnce(&Transaction<'_>) -> AppResult<T>,
) -> AppResult<T> {
    let tx = conn.transaction()?;
    let out = f(&tx)?;
    tx.commit()?;
    Ok(out)
}

/// Trim a user-entered name and check its length (in characters).
pub(crate) fn clean_name(raw: &str, what: &str, max: usize) -> AppResult<String> {
    let name = raw.trim();
    let len = name.chars().count();
    if len == 0 || len > max {
        return Err(AppError::Invalid(format!(
            "{what} must be 1–{max} characters"
        )));
    }
    Ok(name.to_string())
}

/// Check free-text notes.
pub(crate) fn check_notes(notes: &str) -> AppResult<()> {
    if notes.chars().count() > 2000 {
        return Err(AppError::Invalid(
            "notes must be at most 2000 characters".into(),
        ));
    }
    Ok(())
}

/// Turn "no row changed" into a `NotFound` error.
pub(crate) fn expect_changed(changed: usize, what: &str, id: &str) -> AppResult<()> {
    if changed == 0 {
        return Err(AppError::NotFound(format!("{what} {id}")));
    }
    Ok(())
}

/// Count rows of a fixed query with one bound parameter.
pub(crate) fn count(conn: &Connection, sql: &str, param: &str) -> AppResult<i64> {
    Ok(conn.query_row(sql, [param], |r| r.get(0))?)
}

/// Fetch one optional row, mapping "no rows" to `None`.
pub(crate) fn optional<T>(result: rusqlite::Result<T>) -> AppResult<Option<T>> {
    Ok(result.optional()?)
}

/// Map a stored enum text to its Rust value inside a row mapper.
pub(crate) fn decode<T>(value: Option<T>, column: usize, raw: &str) -> rusqlite::Result<T> {
    value.ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            format!("unexpected value “{raw}”").into(),
        )
    })
}

/// Key/value stores exposed to the frontend storage adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Namespace {
    /// User preferences (theme, layout, start page).
    Settings,
}

impl Namespace {
    fn table(self) -> &'static str {
        match self {
            Self::Settings => "settings",
        }
    }
}

pub const MAX_KEY_LEN: usize = 200;
pub const MAX_VALUE_BYTES: usize = 5 * 1024 * 1024;

pub fn kv_all(conn: &Connection, ns: Namespace) -> AppResult<Vec<KvEntry>> {
    let sql = format!("SELECT key, value FROM {} ORDER BY key", ns.table());
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |r| {
        Ok(KvEntry {
            key: r.get(0)?,
            value: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn kv_set(conn: &Connection, ns: Namespace, key: &str, value: &str) -> AppResult<()> {
    if key.is_empty() || key.len() > MAX_KEY_LEN {
        return Err(AppError::Invalid(format!(
            "key must be 1-{MAX_KEY_LEN} bytes"
        )));
    }
    if value.len() > MAX_VALUE_BYTES {
        return Err(AppError::Invalid("value is larger than 5 MiB".into()));
    }
    let sql = format!(
        "INSERT INTO {} (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        ns.table()
    );
    conn.execute(&sql, params![key, value])?;
    Ok(())
}

pub fn kv_remove(conn: &Connection, ns: Namespace, key: &str) -> AppResult<()> {
    let sql = format!("DELETE FROM {} WHERE key = ?1", ns.table());
    conn.execute(&sql, [key])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        crate::database::test_conn()
    }

    #[test]
    fn kv_round_trip() {
        let conn = db();
        kv_set(&conn, Namespace::Settings, "a", "1").unwrap();
        kv_set(&conn, Namespace::Settings, "a", "2").unwrap();
        kv_set(&conn, Namespace::Settings, "b", "3").unwrap();
        let all = kv_all(&conn, Namespace::Settings).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].value, "2");
        kv_remove(&conn, Namespace::Settings, "a").unwrap();
        assert_eq!(kv_all(&conn, Namespace::Settings).unwrap().len(), 1);
    }

    #[test]
    fn kv_rejects_invalid_keys_and_values() {
        let conn = db();
        assert!(matches!(
            kv_set(&conn, Namespace::Settings, "", "v"),
            Err(AppError::Invalid(_))
        ));
        let long_key = "k".repeat(MAX_KEY_LEN + 1);
        assert!(matches!(
            kv_set(&conn, Namespace::Settings, &long_key, "v"),
            Err(AppError::Invalid(_))
        ));
        let big = "x".repeat(MAX_VALUE_BYTES + 1);
        assert!(matches!(
            kv_set(&conn, Namespace::Settings, "k", &big),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn user_input_is_bound_not_interpolated() {
        let conn = db();
        let evil = "x'); DROP TABLE settings; --";
        kv_set(&conn, Namespace::Settings, evil, evil).unwrap();
        let all = kv_all(&conn, Namespace::Settings).unwrap();
        assert_eq!(all[0].key, evil);
        assert_eq!(all[0].value, evil);
    }

    #[test]
    fn unknown_namespace_is_rejected() {
        assert!(serde_json::from_str::<Namespace>("\"settings\"").is_ok());
        assert!(serde_json::from_str::<Namespace>("\"demo\"").is_err());
    }
}
