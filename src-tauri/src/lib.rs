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

use tauri::Manager;

use access::store::ACCESS_FILE_NAME;
use access::{Access, Vault};
use backup::store::BackupStore;
use database::{DB_FILE_NAME, Database};

/// Linux home folders are often readable by other accounts on the computer. Keep the data folder
/// (ledger, backups, access file) to this user, as Android and Windows already do.
#[cfg(target_os = "linux")]
fn keep_private(dir: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// The single-instance plugin needs a D-Bus session and starts a second copy without one. Two copies
/// on one data folder could lose records during a restore, so this lock decides. It is held until
/// the process ends. `None`: another copy has it.
#[cfg(target_os = "linux")]
fn lock_data_folder(dir: &std::path::Path) -> std::io::Result<Option<std::fs::File>> {
    let file = std::fs::File::create(dir.join("running.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Must be the first plugin. A second start shows the window that is already open and exits
    // before it can open the data file.
    #[cfg(any(windows, target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));
    let builder = builder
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
            commands::access::access_remove_password,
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
            commands::import::import_csv_template,
            commands::import::file_save,
            commands::ledger::balance_accounts,
            commands::ledger::balance_totals,
            commands::planning::budget_month,
            commands::planning::budget_set,
            commands::planning::budget_view,
            commands::planning::budget_copy_last_month,
            commands::planning::budget_monthly_set,
            commands::planning::budget_monthly_history,
            commands::planning::report_run,
            commands::planning::insights_run,
            commands::planning::report_export,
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
            commands::alerts::alerts_save_plan,
        ])
        .setup(|app| {
            log::info!(
                "{} v{} starting",
                app.package_info().name,
                app.package_info().version
            );

            let data_dir = app.path().app_data_dir()?;
            #[cfg(target_os = "linux")]
            {
                keep_private(&data_dir)?;
                match lock_data_folder(&data_dir)? {
                    Some(lock) => {
                        app.manage(lock);
                    }
                    None => {
                        eprintln!("Cuneva is already running.");
                        std::process::exit(1);
                    }
                }
            }
            let db = Database::open(&data_dir.join(DB_FILE_NAME))?;
            // The admin verifier lives next to the data file but never inside it.
            let access = Access::open(&data_dir.join(ACCESS_FILE_NAME))?;
            app.manage(Vault::new(db, access));
            // Automatic and safety backups, in app-private storage next to the data file.
            app.manage(BackupStore::open(&data_dir.join("backups"))?);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_data_folder_is_private_to_the_user() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("data");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        super::keep_private(&dir).unwrap();
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn a_second_copy_cannot_use_the_same_data_folder() {
        let dir = tempfile::tempdir().unwrap();
        let first = super::lock_data_folder(dir.path()).unwrap();
        assert!(first.is_some());
        assert!(super::lock_data_folder(dir.path()).unwrap().is_none());
        drop(first);
        assert!(super::lock_data_folder(dir.path()).unwrap().is_some());
    }
}
