//! Settings storage commands. All run off the main thread (`async`) so a slow
//! query never blocks the window event loop.

use tauri::State;

use crate::database::{Database, repo};
use crate::error::AppResult;
use crate::models::KvEntry;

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
