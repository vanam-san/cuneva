//! Settings storage commands (UI preferences only: theme, language, start page). They stay
//! usable while the app is locked, because the setup and unlock screens need them
//! (PROJECT_SHEET D11); the only namespace is `settings`, which holds no financial data.
//! All run off the main thread (`async`) so a slow query never blocks the window event loop.

use tauri::State;

use crate::access::Vault;
use crate::database::repo;
use crate::error::AppResult;
use crate::models::KvEntry;

#[tauri::command(async)]
pub fn kv_load(vault: State<'_, Vault>, ns: repo::Namespace) -> AppResult<Vec<KvEntry>> {
    repo::kv_all(&*vault.prefs_conn()?, ns)
}

#[tauri::command(async)]
pub fn kv_set(
    vault: State<'_, Vault>,
    ns: repo::Namespace,
    key: String,
    value: String,
) -> AppResult<()> {
    repo::kv_set(&*vault.prefs_conn()?, ns, &key, &value)
}

#[tauri::command(async)]
pub fn kv_remove(vault: State<'_, Vault>, ns: repo::Namespace, key: String) -> AppResult<()> {
    repo::kv_remove(&*vault.prefs_conn()?, ns, &key)
}
