//! Diagnostics for Settings → Storage / Developer and the Native Playground.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

use crate::error::{AppError, AppResult};
use crate::models::StorageItem;

/// Upper bound when sizing a directory, so a huge folder cannot stall the UI.
const MAX_WALK_ENTRIES: usize = 20_000;

fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![path.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_WALK_ENTRIES {
                return total;
            }
            // `file_type` does not follow symlinks, so loops are impossible.
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(entry.path()),
                Ok(t) if t.is_file() => total += entry.metadata().map(|m| m.len()).unwrap_or(0),
                _ => {}
            }
        }
    }
    total
}

#[tauri::command(async)]
pub fn storage_info<R: Runtime>(app: AppHandle<R>) -> AppResult<Vec<StorageItem>> {
    let paths = app.path();
    let dirs: [(&str, tauri::Result<PathBuf>); 3] = [
        ("Application data", paths.app_data_dir()),
        ("Logs", paths.app_log_dir()),
        ("Cache", paths.app_cache_dir()),
    ];
    Ok(dirs
        .into_iter()
        .filter_map(|(label, dir)| dir.ok().map(|d| (label, d)))
        .map(|(label, dir)| StorageItem {
            label: label.to_owned(),
            bytes: dir_size(&dir),
            path: dir.display().to_string(),
        })
        .collect())
}

fn newest_log(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "log"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogTail {
    pub path: Option<String>,
    pub lines: Vec<String>,
}

/// Last `lines` lines of the newest log file written by the log plugin.
#[tauri::command(async)]
pub fn read_recent_logs<R: Runtime>(app: AppHandle<R>, lines: Option<usize>) -> AppResult<LogTail> {
    let dir = app.path().app_log_dir()?;
    let Some(file) = newest_log(&dir) else {
        return Ok(LogTail {
            path: None,
            lines: Vec::new(),
        });
    };
    let text = std::fs::read_to_string(&file)?;
    let n = lines.unwrap_or(200).clamp(1, 2000);
    let all: Vec<&str> = text.lines().collect();
    Ok(LogTail {
        path: Some(file.display().to_string()),
        lines: all[all.len().saturating_sub(n)..]
            .iter()
            .map(|l| (*l).to_owned())
            .collect(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pong {
    pub echo: String,
    pub received_at_ms: u128,
}

/// Round-trip test for the IPC bridge (Settings → Developer).
#[tauri::command]
pub fn ipc_ping(message: String) -> AppResult<Pong> {
    if message.len() > 1024 {
        return Err(AppError::Invalid("message is longer than 1 KiB".into()));
    }
    let received_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    Ok(Pong {
        echo: message,
        received_at_ms,
    })
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_size_sums_nested_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a"), [0u8; 10]).unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub").join("b"), [0u8; 5]).unwrap();
        assert_eq!(dir_size(dir.path()), 15);
        assert_eq!(dir_size(&dir.path().join("missing")), 0);
    }

    #[test]
    fn newest_log_picks_log_files_only() {
        let dir = tempfile::tempdir().unwrap();
        assert!(newest_log(dir.path()).is_none());
        std::fs::write(dir.path().join("app.log"), "x").unwrap();
        std::fs::write(dir.path().join("notes.txt"), "x").unwrap();
        assert_eq!(
            newest_log(dir.path()).unwrap().file_name().unwrap(),
            "app.log"
        );
    }

    #[test]
    fn ping_rejects_large_payloads() {
        assert_eq!(ipc_ping("hi".into()).unwrap().echo, "hi");
        assert!(ipc_ping("x".repeat(2000)).is_err());
    }
}
