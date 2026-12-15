mod commands;
mod database;
mod error;
mod models;
#[cfg(desktop)]
mod tray;

use tauri::Manager;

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
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init());

    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());

    builder
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::db::kv_load,
            commands::db::kv_set,
            commands::db::kv_remove,
            commands::db::notes_list,
            commands::db::note_create,
            commands::db::note_update,
            commands::db::note_delete,
            commands::db::activity_list,
            commands::db::activity_add,
            commands::db::db_info,
            commands::db::db_vacuum,
            commands::db::db_reset_demo,
            commands::system::storage_info,
            commands::system::read_recent_logs,
            commands::system::ipc_ping,
            commands::system::tray_available,
            commands::system::tray_menu_action,
        ])
        .setup(|app| {
            log::info!(
                "{} v{} starting",
                app.package_info().name,
                app.package_info().version
            );

            let db_path = app.path().app_data_dir()?.join(DB_FILE_NAME);
            let db = Database::open(&db_path)?;
            app.manage(db);

            // The sandbox folder is the only location the file APIs may use
            // without a dialog (see the fs scope in capabilities/default.json).
            std::fs::create_dir_all(app.path().app_data_dir()?.join("sandbox"))?;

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
