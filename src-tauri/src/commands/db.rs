//! SQLite commands. All run off the main thread (`async`) so a slow query never
//! blocks the window event loop.

use tauri::State;

use crate::database::{Database, migrations, repo};
use crate::error::AppResult;
use crate::models::{Activity, DbInfo, KvEntry, Note, NoteInput};

// ---------------------------------------------------------------- key/value

#[tauri::command(async)]
pub fn kv_load(db: State<'_, Database>, ns: repo::Namespace) -> AppResult<Vec<KvEntry>> {
    repo::kv_all(&*db.conn()?, ns)
}

#[tauri::command(async)]
pub fn kv_set(
    db: State<'_, Database>,
    ns: repo::Namespace,
    key: String,
    value: String,
) -> AppResult<()> {
    repo::kv_set(&*db.conn()?, ns, &key, &value)
}

#[tauri::command(async)]
pub fn kv_remove(db: State<'_, Database>, ns: repo::Namespace, key: String) -> AppResult<()> {
    repo::kv_remove(&*db.conn()?, ns, &key)
}

// ---------------------------------------------------------------- notes

#[tauri::command(async)]
pub fn notes_list(db: State<'_, Database>, query: Option<String>) -> AppResult<Vec<Note>> {
    repo::notes_list(&*db.conn()?, query.as_deref())
}

#[tauri::command(async)]
pub fn note_create(db: State<'_, Database>, input: NoteInput) -> AppResult<Note> {
    repo::note_create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn note_update(db: State<'_, Database>, id: i64, input: NoteInput) -> AppResult<Note> {
    repo::note_update(&*db.conn()?, id, &input)
}

#[tauri::command(async)]
pub fn note_delete(db: State<'_, Database>, id: i64) -> AppResult<()> {
    repo::note_delete(&*db.conn()?, id)
}

// ---------------------------------------------------------------- activity

#[tauri::command(async)]
pub fn activity_list(db: State<'_, Database>, limit: Option<u32>) -> AppResult<Vec<Activity>> {
    repo::activity_list(&*db.conn()?, limit.unwrap_or(50))
}

#[tauri::command(async)]
pub fn activity_add(db: State<'_, Database>, kind: String, message: String) -> AppResult<Activity> {
    repo::activity_add(&*db.conn()?, &kind, &message)
}

// ---------------------------------------------------------------- maintenance

#[tauri::command(async)]
pub fn db_info(db: State<'_, Database>) -> AppResult<DbInfo> {
    let conn = db.conn()?;
    let size_bytes = ["", "-wal", "-shm"]
        .iter()
        .filter_map(|suffix| {
            let mut p = db.path().as_os_str().to_owned();
            p.push(suffix);
            std::fs::metadata(p).ok().map(|m| m.len())
        })
        .sum();
    Ok(DbInfo {
        path: db.path().display().to_string(),
        size_bytes,
        schema_version: repo::schema_version(&conn)?,
        latest_version: migrations::latest_version(),
        sqlite_version: rusqlite::version().to_owned(),
        journal_mode: conn.pragma_query_value(None, "journal_mode", |r| r.get(0))?,
        tables: repo::table_counts(&conn)?,
    })
}

#[tauri::command(async)]
pub fn db_vacuum(db: State<'_, Database>) -> AppResult<()> {
    let conn = db.conn()?;
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
    repo::activity_add(&conn, "database", "Database compacted (VACUUM)")?;
    Ok(())
}

#[tauri::command(async)]
pub fn db_reset_demo(db: State<'_, Database>) -> AppResult<()> {
    repo::reset_demo(&mut *db.conn()?)
}
