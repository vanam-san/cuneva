/// App commands listed here get generated `allow-<command>` permissions. Once an
/// app manifest is declared, a command is only callable from a window whose
/// capability grants it (see `capabilities/*.json`).
const COMMANDS: &[&str] = &[
    "app_info",
    "kv_load",
    "kv_set",
    "kv_remove",
    "notes_list",
    "note_create",
    "note_update",
    "note_delete",
    "activity_list",
    "activity_add",
    "db_info",
    "db_vacuum",
    "db_reset_demo",
    "storage_info",
    "read_recent_logs",
    "ipc_ping",
    "tray_available",
    "tray_menu_action",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
