//! Queries. Every value is bound as a parameter; table names come only from
//! the fixed `Namespace` enum, never from caller-provided strings.

use rusqlite::{Connection, params};
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::models::KvEntry;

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
    use crate::database::migrations;

    fn db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations::migrate(&mut conn).unwrap();
        conn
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
