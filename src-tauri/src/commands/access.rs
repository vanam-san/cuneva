//! App lock commands (Phase 3). These are the only commands, besides UI preferences and app
//! information, that work while the app is locked; each checks its own precondition.

use serde::Serialize;
use tauri::State;

use crate::access::store::AutoLock;
use crate::access::{AccessStatus, Vault, verifier};
use crate::database::repo::{currencies, meta};
use crate::error::AppResult;
use crate::models::Currency;

type V<'a> = State<'a, Vault>;

/// What the setup wizard needs before an admin password exists.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupOptions {
    /// Every ISO 4217 currency, so the wizard can offer a base currency.
    pub currencies: Vec<Currency>,
    /// The data file already holds accounts or transactions (for example after the access
    /// file was deleted). Setup keeps that data.
    pub existing_data: bool,
}

#[tauri::command(async)]
pub fn access_status(vault: V<'_>) -> AppResult<AccessStatus> {
    vault.access().status()
}

#[tauri::command(async)]
pub fn access_setup_options(vault: V<'_>) -> AppResult<SetupOptions> {
    let conn = vault.setup_conn()?;
    Ok(SetupOptions {
        currencies: currencies::list(&conn)?,
        existing_data: meta::has_user_data(&conn)?,
    })
}

/// First run: choose the base currency and create the admin password, then unlock.
#[tauri::command(async)]
pub fn access_setup(
    vault: V<'_>,
    password: String,
    base_currency: String,
) -> AppResult<AccessStatus> {
    // Check the password first, so a refused one changes nothing.
    verifier::check_new_password(&password)?;
    {
        let mut conn = vault.setup_conn()?;
        currencies::set_base(&mut conn, &base_currency)?;
    }
    let status = vault.access().setup(&password)?;
    if let Err(e) = vault
        .conn()
        .and_then(|c| meta::audit(&c, "admin_password_created", ""))
    {
        log::warn!("audit log: {e}");
    }
    Ok(status)
}

#[tauri::command(async)]
pub fn access_unlock(vault: V<'_>, password: String) -> AppResult<AccessStatus> {
    vault.access().unlock(&password)
}

#[tauri::command(async)]
pub fn access_lock(vault: V<'_>) -> AppResult<AccessStatus> {
    vault.access().lock()
}

/// The user is active: keeps the idle auto-lock from firing.
#[tauri::command(async)]
pub fn access_touch(vault: V<'_>) -> AppResult<AccessStatus> {
    vault.access().touch()
}

#[tauri::command(async)]
pub fn access_change_password(
    vault: V<'_>,
    current: String,
    new_password: String,
) -> AppResult<AccessStatus> {
    let status = vault.access().change_password(&current, &new_password)?;
    if let Err(e) = vault
        .conn()
        .and_then(|c| meta::audit(&c, "admin_password_changed", ""))
    {
        log::warn!("audit log: {e}");
    }
    Ok(status)
}

#[tauri::command(async)]
pub fn access_set_auto_lock(vault: V<'_>, auto_lock: AutoLock) -> AppResult<AccessStatus> {
    vault.access().set_auto_lock(auto_lock)
}
