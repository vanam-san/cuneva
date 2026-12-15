//! Deterministic demo records, used on first run and by "Reset demo data".

use rusqlite::{Connection, params};

const DEMO_NOTES: &[(&str, &str, bool)] = &[
    (
        "Welcome to the SQLite demo",
        "These notes live in a local SQLite database. Create, edit, pin and delete them; changes survive a restart.",
        true,
    ),
    (
        "Parameterized queries",
        "Every statement binds values with ?1, ?2… instead of formatting SQL strings.",
        false,
    ),
    (
        "Schema migrations",
        "Numbered .sql files in src-tauri/migrations run once each, tracked by PRAGMA user_version.",
        false,
    ),
];

pub fn seed_demo_records(conn: &Connection) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare("INSERT INTO notes (title, body, pinned) VALUES (?1, ?2, ?3)")?;
    for (title, body, pinned) in DEMO_NOTES {
        stmt.execute(params![title, body, pinned])?;
    }
    conn.execute(
        "INSERT INTO activity_log (kind, message) VALUES (?1, ?2)",
        params!["database", "Database created with demo records"],
    )?;
    Ok(())
}

#[cfg(test)]
pub fn demo_note_count() -> usize {
    DEMO_NOTES.len()
}
