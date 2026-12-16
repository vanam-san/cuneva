//! Desktop system-tray commands.

use tauri::{AppHandle, Runtime};

use crate::error::{AppError, AppResult};

/// Whether the system tray icon was created (desktop only).
#[tauri::command]
pub fn tray_available<R: Runtime>(app: AppHandle<R>) -> bool {
    #[cfg(desktop)]
    {
        app.tray_by_id(crate::tray::TRAY_ID).is_some()
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        false
    }
}

/// Run a tray menu action without clicking the tray. Debug builds only; used by
/// the headless smoke test, where no tray host is available to click.
#[tauri::command]
pub fn tray_menu_action<R: Runtime>(app: AppHandle<R>, id: String) -> AppResult<()> {
    if !cfg!(debug_assertions) {
        return Err(AppError::Invalid("only available in debug builds".into()));
    }
    #[cfg(desktop)]
    {
        crate::tray::handle_menu(&app, &id)
    }
    #[cfg(not(desktop))]
    {
        let _ = (app, id);
        Err(AppError::Invalid("the system tray is desktop-only".into()))
    }
}
