//! System tray (desktop only): show/hide the main window and quit.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::error::{AppError, AppResult};

pub const TRAY_ID: &str = "main";
const MAIN_WINDOW: &str = "main";

pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show window", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Hide window", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&show, &hide, &PredefinedMenuItem::separator(app)?, &quit],
    )?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(app.package_info().name.clone())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if let Err(e) = handle_menu(app, event.id().as_ref()) {
                log::warn!("tray menu action failed: {e}");
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = handle_menu(tray.app_handle(), "show");
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) -> AppResult<()> {
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or_else(|| AppError::NotFound("main window".into()))?;
    match id {
        "show" => {
            window.unminimize()?;
            window.show()?;
            window.set_focus()?;
        }
        "hide" => window.hide()?,
        "quit" => {
            log::info!("quit requested from the tray");
            app.exit(0);
        }
        other => return Err(AppError::Invalid(format!("unknown tray action {other}"))),
    }
    log::info!("tray action: {id}");
    Ok(())
}
