//! Planning commands: the budget (amounts, month view, copy last month), reports, rules (matching, preview
//! and apply to past transactions) and schedules (upcoming list, post, skip, auto-post).
//!
//! "Today" is always the phone's local date, sent by the frontend and checked against the
//! clock ([`dates::check_today`]).

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::State;

use super::backup::open_location;
use crate::access::Vault;
use crate::backup::store::{BackupStore, Kind};
use crate::database::repo::budget::{BudgetView, MonthlyBudgetHistory};
use crate::database::repo::insights::{self, Insights, InsightsInput};
use crate::database::repo::reports::{self, Report, ReportInput};
use crate::database::repo::rules::{RuleApplyResult, RulePreview};
use crate::database::repo::schedules::{AutoPostResult, Occurrence, PostEdit};
use crate::database::repo::{budget, rules, schedules};
use crate::error::{AppError, AppResult};
use crate::export::report::{self as export_report, ReportView};
use crate::models::{BudgetEntry, Rule, RuleInput, Schedule, ScheduleInput, Transaction};
use crate::money::Money;
use crate::services::dates;
use crate::services::rules::Mode;

type Db<'a> = State<'a, Vault>;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[tauri::command(async)]
pub fn budget_month(db: Db<'_>, month: String) -> AppResult<Vec<BudgetEntry>> {
    budget::month(&*db.conn()?, &month)
}

#[tauri::command(async)]
pub fn budget_set(db: Db<'_>, entry: BudgetEntry) -> AppResult<BudgetEntry> {
    budget::set(&*db.conn()?, &entry)
}

/// The budget screen for a month (`YYYY-MM`), every amount in the base currency.
#[tauri::command(async)]
pub fn budget_view(db: Db<'_>, month: String) -> AppResult<BudgetView> {
    budget::view(&*db.conn()?, &month)
}

/// Set the overall monthly budget from `month` (`YYYY-MM`) on; `None` or 0 turns it off.
#[tauri::command(async)]
pub fn budget_monthly_set(db: Db<'_>, month: String, amount: Option<Money>) -> AppResult<()> {
    budget::set_monthly(&*db.conn()?, &month, amount)
}

/// The overall monthly budget for the `months` months ending with `to`.
#[tauri::command(async)]
pub fn budget_monthly_history(
    db: Db<'_>,
    to: String,
    months: u32,
) -> AppResult<MonthlyBudgetHistory> {
    budget::monthly_history(&*db.conn()?, &to, months)
}

/// Copy last month's assigned amounts into categories with nothing assigned yet.
#[tauri::command(async)]
pub fn budget_copy_last_month(db: Db<'_>, month: String) -> AppResult<u32> {
    budget::copy_last_month(&mut *db.conn()?, &month)
}

/// Reports for a date range, in the base currency.
#[tauri::command(async)]
pub fn report_run(db: Db<'_>, input: ReportInput) -> AppResult<Report> {
    reports::run(&*db.conn()?, &input)
}

/// The Visualizations page: the same money as a report, cut by day, payee, tag and account.
#[tauri::command(async)]
pub fn insights_run(db: Db<'_>, input: InsightsInput) -> AppResult<Insights> {
    insights::run(&*db.conn()?, &input)
}

/// Write one view of a report as an Excel workbook to the place the user picked (Phase 8).
/// Returns how many data rows it has.
#[tauri::command(async)]
pub fn report_export(
    app: tauri::AppHandle,
    db: Db<'_>,
    target: String,
    input: ReportInput,
    view: ReportView,
) -> AppResult<usize> {
    let (bytes, rows) = {
        let conn = db.conn()?;
        let report = reports::run(&conn, &input)?;
        let names = export_report::category_names(&conn)?;
        export_report::workbook(&report, view, &names)?
    };
    let mut out = open_location(&app, &target, true)?;
    out.write_all(&bytes)?;
    out.flush()?;
    // Some document providers hand out descriptors that cannot be synced; the data is written.
    if let Err(e) = out.sync_all() {
        log::debug!("sync after report export: {e}");
    }
    if let Err(e) = db.conn().and_then(|c| {
        crate::database::repo::meta::audit(
            &c,
            "export",
            &format!(
                "report {} {} to {} as xlsx ({rows} row(s))",
                view.title(),
                input.from,
                input.to
            ),
        )
    }) {
        log::warn!("audit log: {e}");
    }
    Ok(rows)
}

#[tauri::command(async)]
pub fn rule_list(db: Db<'_>) -> AppResult<Vec<Rule>> {
    rules::list(&*db.conn()?)
}

#[tauri::command(async)]
pub fn rule_create(db: Db<'_>, input: RuleInput) -> AppResult<Rule> {
    rules::create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn rule_update(db: Db<'_>, id: String, input: RuleInput) -> AppResult<Rule> {
    rules::update(&*db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn rule_delete(db: Db<'_>, id: String) -> AppResult<()> {
    rules::delete(&*db.conn()?, &id)
}

#[tauri::command(async)]
pub fn rule_reorder(db: Db<'_>, ids: Vec<String>) -> AppResult<Vec<Rule>> {
    rules::reorder(&mut *db.conn()?, &ids)
}

#[tauri::command(async)]
pub fn schedule_list(db: Db<'_>) -> AppResult<Vec<Schedule>> {
    schedules::list(&*db.conn()?)
}

#[tauri::command(async)]
pub fn schedule_create(db: Db<'_>, input: ScheduleInput) -> AppResult<Schedule> {
    schedules::create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn schedule_update(db: Db<'_>, id: String, input: ScheduleInput) -> AppResult<Schedule> {
    schedules::update(&*db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn schedule_delete(db: Db<'_>, id: String) -> AppResult<()> {
    schedules::delete(&*db.conn()?, &id)
}

/// What a rule (as it is in the editor) would change in past transactions from `from_date`.
#[tauri::command(async)]
pub fn rule_preview(
    db: Db<'_>,
    rule_id: Option<String>,
    input: RuleInput,
    from_date: Option<String>,
    mode: Option<Mode>,
) -> AppResult<RulePreview> {
    rules::preview(
        &*db.conn()?,
        rule_id.as_deref(),
        &input,
        from_date.as_deref(),
        mode.unwrap_or_default(),
    )
}

/// Apply a saved rule to past transactions. A safety backup is made first when anything
/// would change, so the change can be undone by restoring it.
#[tauri::command(async)]
pub fn rule_apply(
    db: Db<'_>,
    store: State<'_, BackupStore>,
    id: String,
    from_date: Option<String>,
    mode: Option<Mode>,
) -> AppResult<RuleApplyResult> {
    let mode = mode.unwrap_or_default();
    let mut conn = db.conn()?;
    let rule = rules::get(&conn, &id)?;
    let input = RuleInput {
        name: rule.name,
        enabled: true,
        match_mode: rule.match_mode,
        conditions: rule.conditions,
        actions: rule.actions,
    };
    let preview = rules::preview(&conn, Some(&id), &input, from_date.as_deref(), mode)?;
    if preview.changed == 0 {
        return Ok(RuleApplyResult {
            changed: 0,
            safety_backup: None,
        });
    }
    let backup = store.create(&conn, Kind::Safety, now_ms())?;
    let changed = rules::apply(&mut conn, &id, from_date.as_deref(), mode)?;
    Ok(RuleApplyResult {
        changed,
        safety_backup: Some(backup.id),
    })
}

/// The dates due from today's until `days` ahead (overdue ones included).
#[tauri::command(async)]
pub fn schedule_upcoming(db: Db<'_>, today: String, days: u32) -> AppResult<Vec<Occurrence>> {
    let today = dates::check_today(&today)?;
    let until = today
        .add_days(i64::from(days))
        .ok_or_else(|| AppError::Invalid("look ahead fewer days".into()))?;
    schedules::upcoming(&*db.conn()?, today, until)
}

/// Post a schedule's next date now, with the changes made in the sheet.
#[tauri::command(async)]
pub fn schedule_post(
    db: Db<'_>,
    id: String,
    date: String,
    edit: Option<PostEdit>,
) -> AppResult<Vec<Transaction>> {
    schedules::post(&mut *db.conn()?, &id, &date, &edit.unwrap_or_default())
}

#[tauri::command(async)]
pub fn schedule_skip(db: Db<'_>, id: String, date: String) -> AppResult<Schedule> {
    schedules::skip(&mut *db.conn()?, &id, &date)
}

/// Post what the auto-post schedules have due, once after each unlock.
#[tauri::command(async)]
pub fn schedule_auto_post(
    db: Db<'_>,
    today: String,
    confirm_gap: Option<bool>,
) -> AppResult<AutoPostResult> {
    let today = dates::check_today(&today)?;
    schedules::auto_post(&mut *db.conn()?, today, confirm_gap.unwrap_or(false))
}
