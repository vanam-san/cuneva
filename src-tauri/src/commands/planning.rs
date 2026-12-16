//! Planning commands: budget amounts, rules and schedules. They store and validate data;
//! budget maths (Phase 7), rule matching and schedule posting (Phase 6) come later.

use tauri::State;

use crate::database::Database;
use crate::database::repo::{budget, rules, schedules};
use crate::error::AppResult;
use crate::models::{BudgetEntry, Rule, RuleInput, Schedule, ScheduleInput};

type Db<'a> = State<'a, Database>;

#[tauri::command(async)]
pub fn budget_month(db: Db<'_>, month: String) -> AppResult<Vec<BudgetEntry>> {
    budget::month(&*db.conn()?, &month)
}

#[tauri::command(async)]
pub fn budget_set(db: Db<'_>, entry: BudgetEntry) -> AppResult<BudgetEntry> {
    budget::set(&*db.conn()?, &entry)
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
