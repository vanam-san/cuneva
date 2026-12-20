//! Saves the schedule-alert plan for Cuneva's boot receiver (see `services/alert_plan.rs`).

use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager, Runtime};

use crate::access::store::write_atomically;
use crate::error::{AppError, AppResult};
use crate::services::alert_plan::{self, PLAN_FILE_NAME, PlannedAlert};

/// Replace the saved plan with `alerts` (an empty list clears it). Returns the new generation.
#[tauri::command]
pub fn alerts_save_plan<R: Runtime>(
    app: AppHandle<R>,
    alerts: Vec<PlannedAlert>,
) -> AppResult<u64> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| AppError::Invalid(format!("clock: {e}")))?
        .as_millis() as i64;
    let alerts = alert_plan::validate(alerts, now_ms)?;
    let path = app.path().app_data_dir()?.join(PLAN_FILE_NAME);
    let previous = std::fs::read(&path).ok();
    let plan = alert_plan::next_plan(previous.as_deref(), alerts);
    let json = serde_json::to_vec(&plan)
        .map_err(|e| AppError::Invalid(format!("alert plan encoding: {e}")))?;
    write_atomically(&path, &json)?;
    log::info!(
        "alert plan saved: {} alerts, generation {}",
        plan.alerts.len(),
        plan.generation
    );
    Ok(plan.generation)
}
