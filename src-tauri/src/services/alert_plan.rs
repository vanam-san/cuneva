//! The schedule-alert plan kept for Cuneva's own boot receiver (Phase 8).
//!
//! Each time the app sets its schedule alerts through the notification plugin, it also saves
//! the same list here, as `alerts-plan.json` in the app's private data folder. After the phone
//! restarts, `BootReceiver.kt` reads the file and sets the alerts that are still in the future
//! again, without the app being opened (the plugin's own restore saves nothing usable).
//!
//! Every save gets a new `generation`. An alarm set at boot carries the generation it came from
//! and shows its alert only if the file still has that generation: once the app is opened and
//! sets its alerts again, alarms left over from the boot do nothing, so no alert is shown twice.
//!
//! The text is what the alert itself shows: by default no names or amounts (D20).

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const PLAN_FILE_NAME: &str = "alerts-plan.json";
pub const PLAN_VERSION: u32 = 1;

/// Channels a schedule alert may use (the budget channel is for immediate alerts only).
pub const CHANNELS: [&str; 2] = ["bills-due", "overdue"];
/// Ids of schedule alerts: bill due, overdue and the "not opened" reminder (alerts.ts).
pub const ID_RANGE: std::ops::Range<i64> = 1_000_000..4_000_000;
/// 14 days of bill and overdue alerts plus the reminder fit well under this.
pub const MAX_ALERTS: usize = 64;
pub const MAX_TITLE: usize = 120;
pub const MAX_BODY: usize = 300;
const DAY_MS: i64 = 86_400_000;
/// Alerts lie within the 14-day horizon; a little slack for the phone's time zone.
const MAX_AHEAD_MS: i64 = 60 * DAY_MS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedAlert {
    pub id: i64,
    pub channel_id: String,
    /// When it goes off, in milliseconds since 1970 (UTC).
    pub at: i64,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertPlan {
    pub version: u32,
    pub generation: u64,
    pub alerts: Vec<PlannedAlert>,
}

/// Check the alerts the frontend planned. Past alerts are dropped (they would go off at once
/// after a restart); anything malformed is refused.
pub fn validate(alerts: Vec<PlannedAlert>, now_ms: i64) -> AppResult<Vec<PlannedAlert>> {
    if alerts.len() > MAX_ALERTS {
        return Err(AppError::Invalid(format!(
            "too many alerts ({} > {MAX_ALERTS})",
            alerts.len()
        )));
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(alerts.len());
    for a in alerts {
        if !ID_RANGE.contains(&a.id) {
            return Err(AppError::Invalid(format!(
                "alert id {} is out of range",
                a.id
            )));
        }
        if !seen.insert(a.id) {
            return Err(AppError::Invalid(format!("alert id {} is repeated", a.id)));
        }
        if !CHANNELS.contains(&a.channel_id.as_str()) {
            return Err(AppError::Invalid(format!(
                "unknown alert channel {}",
                a.channel_id
            )));
        }
        let title_len = a.title.chars().count();
        if title_len == 0 || title_len > MAX_TITLE || a.body.chars().count() > MAX_BODY {
            return Err(AppError::Invalid("alert text is empty or too long".into()));
        }
        if a.at > now_ms + MAX_AHEAD_MS {
            return Err(AppError::Invalid(format!(
                "alert {} is too far ahead",
                a.id
            )));
        }
        if a.at <= now_ms {
            continue;
        }
        out.push(a);
    }
    out.sort_by_key(|a| (a.at, a.id));
    Ok(out)
}

/// The next plan: the previous generation plus one (1 when there was none).
pub fn next_plan(previous: Option<&[u8]>, alerts: Vec<PlannedAlert>) -> AlertPlan {
    let generation = previous
        .and_then(|bytes| serde_json::from_slice::<AlertPlan>(bytes).ok())
        .map_or(0, |p| p.generation)
        .wrapping_add(1)
        .max(1);
    AlertPlan {
        version: PLAN_VERSION,
        generation,
        alerts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn alert(id: i64, at: i64) -> PlannedAlert {
        PlannedAlert {
            id,
            channel_id: "bills-due".into(),
            at,
            title: "A bill is due tomorrow".into(),
            body: "Open Cuneva to see them.".into(),
        }
    }

    #[test]
    fn keeps_future_alerts_in_time_order_and_drops_past_ones() {
        let out = validate(
            vec![
                alert(1_000_003, NOW + 3 * DAY_MS),
                alert(1_000_001, NOW - 1),
                alert(1_000_002, NOW + DAY_MS),
            ],
            NOW,
        )
        .unwrap();
        assert_eq!(
            out.iter().map(|a| a.id).collect::<Vec<_>>(),
            [1_000_002, 1_000_003]
        );
    }

    #[test]
    fn refuses_malformed_alerts() {
        let bad = |a: PlannedAlert| validate(vec![a], NOW).is_err();
        assert!(
            bad(alert(4_000_000, NOW + 1)),
            "budget ids are not schedule alerts"
        );
        assert!(bad(alert(999_999, NOW + 1)));
        assert!(bad(PlannedAlert {
            channel_id: "budget".into(),
            ..alert(1_000_000, NOW + 1)
        }));
        assert!(bad(PlannedAlert {
            title: String::new(),
            ..alert(1_000_000, NOW + 1)
        }));
        assert!(bad(PlannedAlert {
            body: "x".repeat(MAX_BODY + 1),
            ..alert(1_000_000, NOW + 1)
        }));
        assert!(bad(alert(1_000_000, NOW + MAX_AHEAD_MS + 1)));
        assert!(
            validate(
                vec![alert(1_000_000, NOW + 1), alert(1_000_000, NOW + 2)],
                NOW
            )
            .is_err()
        );
        let many = (0..=MAX_ALERTS as i64)
            .map(|i| alert(1_000_000 + i, NOW + 1))
            .collect();
        assert!(validate(many, NOW).is_err());
    }

    #[test]
    fn each_save_gets_a_new_generation() {
        let first = next_plan(None, vec![]);
        assert_eq!(first.generation, 1);
        let bytes = serde_json::to_vec(&first).unwrap();
        let second = next_plan(Some(&bytes), vec![alert(1_000_000, NOW + 1)]);
        assert_eq!(second.generation, 2);
        assert_eq!(next_plan(Some(b"not json"), vec![]).generation, 1);
    }

    #[test]
    fn writes_the_shape_the_boot_receiver_reads() {
        let plan = next_plan(None, vec![alert(1_000_000, NOW + 1)]);
        let json: serde_json::Value = serde_json::to_value(&plan).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["generation"], 1);
        let a = &json["alerts"][0];
        for key in ["id", "channelId", "at", "title", "body"] {
            assert!(!a[key].is_null(), "{key} missing");
        }
        assert_eq!(a["at"], NOW + 1);
    }
}
