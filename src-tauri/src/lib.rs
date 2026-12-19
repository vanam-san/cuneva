mod access;
mod backup;
mod commands;
mod database;
mod error;
mod export;
mod ids;
mod import;
mod models;
mod money;
mod services;
#[cfg(desktop)]
mod tray;

use tauri::Manager;

use access::store::ACCESS_FILE_NAME;
use access::{Access, Vault};
use backup::store::BackupStore;
use database::{DB_FILE_NAME, Database};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Debug
                } else {
                    log::LevelFilter::Info
                })
                .build(),
        )
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        // Remembers folders the user picked in a dialog across restarts.
        .plugin(tauri_plugin_persisted_scope::init())
        .plugin(tauri_plugin_notification::init());

    builder
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::access::access_status,
            commands::access::access_setup_options,
            commands::access::access_setup,
            commands::access::access_unlock,
            commands::access::access_lock,
            commands::access::access_touch,
            commands::access::access_change_password,
            commands::access::access_set_auto_lock,
            commands::backup::access_setup_restore,
            commands::backup::backup_status,
            commands::backup::backup_list,
            commands::backup::backup_auto,
            commands::backup::backup_export,
            commands::backup::backup_export_local,
            commands::backup::backup_inspect,
            commands::backup::backup_restore,
            commands::backup::backup_restore_local,
            commands::backup::backup_set_encryption,
            commands::backup::backup_set_auto,
            commands::db::kv_load,
            commands::db::kv_set,
            commands::db::kv_remove,
            commands::ledger::meta_info,
            commands::ledger::currency_list,
            commands::ledger::currency_set_enabled,
            commands::ledger::currency_set_base,
            commands::ledger::rate_list,
            commands::ledger::rate_set,
            commands::ledger::rate_delete,
            commands::ledger::rate_find,
            commands::ledger::rate_in_effect,
            commands::ledger::account_list,
            commands::ledger::account_create,
            commands::ledger::account_update,
            commands::ledger::account_set_archived,
            commands::ledger::account_delete,
            commands::ledger::category_tree,
            commands::ledger::category_group_create,
            commands::ledger::category_group_update,
            commands::ledger::category_group_delete,
            commands::ledger::category_create,
            commands::ledger::category_update,
            commands::ledger::category_delete,
            commands::ledger::payee_list,
            commands::ledger::payee_create,
            commands::ledger::payee_update,
            commands::ledger::payee_delete,
            commands::ledger::tag_list,
            commands::ledger::tag_create,
            commands::ledger::tag_update,
            commands::ledger::tag_delete,
            commands::ledger::transaction_list,
            commands::ledger::transaction_get,
            commands::ledger::transaction_create,
            commands::ledger::transaction_update,
            commands::ledger::transaction_delete,
            commands::ledger::transfer_create,
            commands::ledger::transfer_update,
            commands::ledger::transaction_summary,
            commands::ledger::transaction_bulk_update,
            commands::ledger::transaction_bulk_delete,
            commands::ledger::account_reconcile,
            commands::ledger::payee_merge,
            commands::ledger::payee_usual_category,
            commands::import::import_preview,
            commands::import::import_commit,
            commands::import::import_undo,
            commands::import::rate_import_preview,
            commands::import::rate_import_commit,
            commands::import::import_batch_list,
            commands::import::transaction_export,
            commands::ledger::balance_accounts,
            commands::ledger::balance_totals,
            commands::planning::budget_month,
            commands::planning::budget_set,
            commands::planning::budget_view,
            commands::planning::budget_copy_last_month,
            commands::planning::report_run,
            commands::planning::rule_list,
            commands::planning::rule_create,
            commands::planning::rule_update,
            commands::planning::rule_delete,
            commands::planning::rule_reorder,
            commands::planning::schedule_list,
            commands::planning::schedule_create,
            commands::planning::schedule_update,
            commands::planning::schedule_delete,
            commands::planning::rule_preview,
            commands::planning::rule_apply,
            commands::planning::schedule_upcoming,
            commands::planning::schedule_post,
            commands::planning::schedule_skip,
            commands::planning::schedule_auto_post,
            commands::system::tray_available,
            commands::system::tray_menu_action,
        ])
        .setup(|app| {
            log::info!(
                "{} v{} starting",
                app.package_info().name,
                app.package_info().version
            );

            let data_dir = app.path().app_data_dir()?;
            let db = Database::open(&data_dir.join(DB_FILE_NAME))?;
            // The admin verifier lives next to the data file but never inside it.
            let access = Access::open(&data_dir.join(ACCESS_FILE_NAME))?;
            app.manage(Vault::new(db, access));
            // Automatic and safety backups, in app-private storage next to the data file.
            app.manage(BackupStore::open(&data_dir.join("backups"))?);

            #[cfg(desktop)]
            if let Err(e) = tray::create(app.handle()) {
                // Some Linux desktops have no tray host; the app still runs.
                log::warn!("system tray unavailable: {e}");
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
