//! Queries. Every value is bound as a parameter; table names come only from
//! the fixed `Namespace` enum, never from caller-provided strings.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Deserialize;

use super::{migrations, seed};
use crate::error::{AppError, AppResult};
use crate::models::{Activity, KvEntry, Note, NoteInput, TableInfo};

/// Key/value stores exposed to the frontend storage adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Namespace {
    /// User preferences; kept by "Reset demo data".
    Settings,
    /// Showcase feature state; cleared by "Reset demo data".
    Demo,
}

impl Namespace {
    fn table(self) -> &'static str {
        match self {
            Self::Settings => "settings",
            Self::Demo => "demo_state",
        }
    }
}

pub const MAX_KEY_LEN: usize = 200;
pub const MAX_VALUE_BYTES: usize = 5 * 1024 * 1024;
const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_BYTES: usize = 100 * 1024;
const MAX_KIND_CHARS: usize = 40;
const MAX_MESSAGE_CHARS: usize = 500;

/// Tables listed in Settings → Database, in display order.
const TABLES: &[&str] = &["settings", "demo_state", "notes", "activity_log"];

// ---------------------------------------------------------------- key/value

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
pub fn kv_clear(conn: &Connection, ns: Namespace) -> AppResult<usize> {
    let sql = format!("DELETE FROM {}", ns.table());
    Ok(conn.execute(&sql, [])?)
}

// ---------------------------------------------------------------- notes

fn note_from_row(r: &Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        title: r.get(1)?,
        body: r.get(2)?,
        pinned: r.get(3)?,
        created_at: r.get(4)?,
        updated_at: r.get(5)?,
    })
}

const NOTE_COLUMNS: &str = "id, title, body, pinned, created_at, updated_at";

fn validate_note(input: &NoteInput) -> AppResult<String> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(AppError::Invalid("title is required".into()));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::Invalid(format!(
            "title is longer than {MAX_TITLE_CHARS} characters"
        )));
    }
    if input.body.len() > MAX_BODY_BYTES {
        return Err(AppError::Invalid("body is larger than 100 KiB".into()));
    }
    Ok(title.to_owned())
}

/// List notes, optionally filtered by a case-insensitive search in title/body.
pub fn notes_list(conn: &Connection, query: Option<&str>) -> AppResult<Vec<Note>> {
    let pattern = query.map(str::trim).filter(|q| !q.is_empty()).map(|q| {
        // Escape LIKE wildcards so user input is matched literally.
        let escaped = q
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        format!("%{escaped}%")
    });
    let sql = format!(
        "SELECT {NOTE_COLUMNS} FROM notes
         WHERE ?1 IS NULL OR title LIKE ?1 ESCAPE '\\' OR body LIKE ?1 ESCAPE '\\'
         ORDER BY pinned DESC, updated_at DESC, id DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([pattern], note_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn note_get(conn: &Connection, id: i64) -> AppResult<Note> {
    conn.query_row(
        &format!("SELECT {NOTE_COLUMNS} FROM notes WHERE id = ?1"),
        [id],
        note_from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound(format!("note {id}")))
}

pub fn note_create(conn: &Connection, input: &NoteInput) -> AppResult<Note> {
    let title = validate_note(input)?;
    conn.execute(
        "INSERT INTO notes (title, body, pinned) VALUES (?1, ?2, ?3)",
        params![title, input.body, input.pinned],
    )?;
    let note = note_get(conn, conn.last_insert_rowid())?;
    activity_add(conn, "notes", &format!("Created note “{}”", note.title))?;
    Ok(note)
}

pub fn note_update(conn: &Connection, id: i64, input: &NoteInput) -> AppResult<Note> {
    let title = validate_note(input)?;
    let changed = conn.execute(
        "UPDATE notes SET title = ?1, body = ?2, pinned = ?3,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?4",
        params![title, input.body, input.pinned, id],
    )?;
    if changed == 0 {
        return Err(AppError::NotFound(format!("note {id}")));
    }
    let note = note_get(conn, id)?;
    activity_add(conn, "notes", &format!("Updated note “{}”", note.title))?;
    Ok(note)
}

pub fn note_delete(conn: &Connection, id: i64) -> AppResult<()> {
    let note = note_get(conn, id)?;
    conn.execute("DELETE FROM notes WHERE id = ?1", [id])?;
    activity_add(conn, "notes", &format!("Deleted note “{}”", note.title))?;
    Ok(())
}

// ---------------------------------------------------------------- activity

pub fn activity_add(conn: &Connection, kind: &str, message: &str) -> AppResult<Activity> {
    let kind = kind.trim();
    let message = message.trim();
    if kind.is_empty() || kind.chars().count() > MAX_KIND_CHARS {
        return Err(AppError::Invalid(format!(
            "kind must be 1-{MAX_KIND_CHARS} characters"
        )));
    }
    if message.is_empty() || message.chars().count() > MAX_MESSAGE_CHARS {
        return Err(AppError::Invalid(format!(
            "message must be 1-{MAX_MESSAGE_CHARS} characters"
        )));
    }
    conn.execute(
        "INSERT INTO activity_log (kind, message) VALUES (?1, ?2)",
        params![kind, message],
    )?;
    let id = conn.last_insert_rowid();
    Ok(conn.query_row(
        "SELECT id, kind, message, created_at FROM activity_log WHERE id = ?1",
        [id],
        |r| {
            Ok(Activity {
                id: r.get(0)?,
                kind: r.get(1)?,
                message: r.get(2)?,
                created_at: r.get(3)?,
            })
        },
    )?)
}

pub fn activity_list(conn: &Connection, limit: u32) -> AppResult<Vec<Activity>> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, message, created_at FROM activity_log
         ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit.clamp(1, 500)], |r| {
        Ok(Activity {
            id: r.get(0)?,
            kind: r.get(1)?,
            message: r.get(2)?,
            created_at: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// ---------------------------------------------------------------- maintenance

pub fn table_counts(conn: &Connection) -> AppResult<Vec<TableInfo>> {
    TABLES
        .iter()
        .map(|name| {
            let rows = conn.query_row(&format!("SELECT count(*) FROM {name}"), [], |r| r.get(0))?;
            Ok(TableInfo {
                name: (*name).to_owned(),
                rows,
            })
        })
        .collect()
}

/// Clear demo state, restore demo notes and restart the activity history.
/// User preferences in `settings` are kept.
pub fn reset_demo(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM demo_state", [])?;
    tx.execute("DELETE FROM notes", [])?;
    tx.execute("DELETE FROM activity_log", [])?;
    seed::seed_demo_records(&tx)?;
    tx.execute(
        "INSERT INTO activity_log (kind, message) VALUES ('database', 'Demo data reset')",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn schema_version(conn: &Connection) -> AppResult<i64> {
    Ok(migrations::current_version(conn)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations::migrate(&mut conn).unwrap();
        conn
    }

    fn input(title: &str) -> NoteInput {
        NoteInput {
            title: title.into(),
            body: "body".into(),
            pinned: false,
        }
    }

    #[test]
    fn seeds_demo_notes() {
        let conn = db();
        assert_eq!(
            notes_list(&conn, None).unwrap().len(),
            seed::demo_note_count()
        );
    }

    #[test]
    fn note_crud_round_trip() {
        let conn = db();
        let created = note_create(&conn, &input("  Shopping  ")).unwrap();
        assert_eq!(created.title, "Shopping");
        assert!(!created.pinned);

        let updated = note_update(
            &conn,
            created.id,
            &NoteInput {
                title: "Groceries".into(),
                body: "milk".into(),
                pinned: true,
            },
        )
        .unwrap();
        assert_eq!(updated.title, "Groceries");
        assert!(updated.pinned);
        assert_eq!(
            notes_list(&conn, None).unwrap()[0].id,
            created.id,
            "pinned first"
        );

        note_delete(&conn, created.id).unwrap();
        assert!(matches!(
            note_get(&conn, created.id),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            note_delete(&conn, created.id),
            Err(AppError::NotFound(_))
        ));
        assert!(matches!(
            note_update(&conn, created.id, &input("x")),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn rejects_invalid_notes() {
        let conn = db();
        assert!(matches!(
            note_create(&conn, &input("   ")),
            Err(AppError::Invalid(_))
        ));
        let long = "x".repeat(201);
        assert!(matches!(
            note_create(&conn, &input(&long)),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn user_input_is_bound_not_interpolated() {
        let conn = db();
        let evil = "x'); DROP TABLE notes; --";
        let note = note_create(&conn, &input(evil)).unwrap();
        assert_eq!(note.title, evil);
        assert_eq!(notes_list(&conn, Some(evil)).unwrap().len(), 1);
        assert!(table_counts(&conn).is_ok(), "notes table still exists");
    }

    #[test]
    fn search_treats_wildcards_literally() {
        let conn = db();
        note_create(&conn, &input("100% done")).unwrap();
        assert_eq!(notes_list(&conn, Some("%")).unwrap().len(), 1);
        // As a wildcard, `_` would let "1_0" match "100% done".
        assert_eq!(notes_list(&conn, Some("1_0")).unwrap().len(), 0);
        assert_eq!(
            notes_list(&conn, Some("PARAMETERIZED")).unwrap().len(),
            1,
            "case-insensitive"
        );
    }

    #[test]
    fn kv_namespaces_are_isolated() {
        let conn = db();
        kv_set(&conn, Namespace::Settings, "a", "1").unwrap();
        kv_set(&conn, Namespace::Demo, "a", "2").unwrap();
        kv_set(&conn, Namespace::Demo, "a", "3").unwrap();
        assert_eq!(kv_all(&conn, Namespace::Settings).unwrap()[0].value, "1");
        assert_eq!(kv_all(&conn, Namespace::Demo).unwrap()[0].value, "3");
        kv_remove(&conn, Namespace::Demo, "a").unwrap();
        assert!(kv_all(&conn, Namespace::Demo).unwrap().is_empty());
        assert_eq!(kv_clear(&conn, Namespace::Settings).unwrap(), 1);
        assert!(matches!(
            kv_set(&conn, Namespace::Demo, "", "v"),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn reset_keeps_settings_and_restores_demo() {
        let mut conn = db();
        kv_set(&conn, Namespace::Settings, "pref", "keep").unwrap();
        kv_set(&conn, Namespace::Demo, "uitemplate:demo:kanban", "{}").unwrap();
        note_create(&conn, &input("extra")).unwrap();
        reset_demo(&mut conn).unwrap();
        assert_eq!(kv_all(&conn, Namespace::Settings).unwrap().len(), 1);
        assert!(kv_all(&conn, Namespace::Demo).unwrap().is_empty());
        assert_eq!(
            notes_list(&conn, None).unwrap().len(),
            seed::demo_note_count()
        );
        assert_eq!(
            activity_list(&conn, 10).unwrap()[0].message,
            "Demo data reset"
        );
    }

    #[test]
    fn activity_is_newest_first_and_validated() {
        let conn = db();
        activity_add(&conn, "test", "first").unwrap();
        activity_add(&conn, "test", "second").unwrap();
        assert_eq!(activity_list(&conn, 1).unwrap()[0].message, "second");
        assert!(activity_add(&conn, "", "m").is_err());
        assert!(activity_add(&conn, "k", "").is_err());
    }
}
