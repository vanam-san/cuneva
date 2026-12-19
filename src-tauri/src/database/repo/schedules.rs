//! Recurring transaction templates (bills, salary): storage, the upcoming list, posting,
//! skipping and auto-post. The date maths is in [`crate::services::recurrence`].
//!
//! `next_date` is the next *nominal* date of the series that has been neither posted nor
//! skipped (`NULL` once the series has ended). Posting or skipping names that date, so the
//! same date can never be posted twice.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::{
    NOW, check_notes, clean_name, expect_changed, in_tx, meta, optional, rules, transactions,
};
use crate::error::{AppError, AppResult};
use crate::ids::{check_date, check_id, check_opt_id, new_id};
use crate::models::{
    ClearedState, Frequency, FrequencyUnit, Schedule, ScheduleInput, Transaction, TransactionInput,
    TransferInput,
};
use crate::money::Money;
use crate::services::dates::Date;
use crate::services::recurrence::{CATCH_UP_LIMIT, Recurrence};

/// The last day auto-post ran, in the `settings` table, to notice a clock set back.
pub const LAST_AUTO_POST_KEY: &str = "cuneva:schedules:last-auto-post";
/// After this many days without a run, auto-post asks before catching up.
pub const ASK_AFTER_DAYS: i64 = 45;
/// The upcoming list looks at most this far ahead.
pub const MAX_LOOKAHEAD_DAYS: i64 = 400;

const COLUMNS: &str = "id, name, account_id, transfer_account_id, amount, payee_id, category_id, \
                       notes, frequency, start_date, end_date, next_date, auto_post, active";

fn schedule_row(r: &Row<'_>) -> rusqlite::Result<Schedule> {
    let frequency: String = r.get(8)?;
    Ok(Schedule {
        id: r.get(0)?,
        name: r.get(1)?,
        account_id: r.get(2)?,
        transfer_account_id: r.get(3)?,
        amount: r.get(4)?,
        payee_id: r.get(5)?,
        category_id: r.get(6)?,
        notes: r.get(7)?,
        frequency: serde_json::from_str(&frequency).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(e))
        })?,
        start_date: r.get(9)?,
        end_date: r.get(10)?,
        next_date: r.get(11)?,
        auto_post: r.get(12)?,
        active: r.get(13)?,
    })
}

pub fn list(conn: &Connection) -> AppResult<Vec<Schedule>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM schedules ORDER BY active DESC, next_date IS NULL, next_date, name"
    ))?;
    let rows = stmt.query_map([], schedule_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Schedule> {
    optional(conn.query_row(
        &format!("SELECT {COLUMNS} FROM schedules WHERE id = ?1"),
        [id],
        schedule_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("schedule {id}")))
}

fn check_frequency(f: &Frequency) -> AppResult<()> {
    if !(1..=999).contains(&f.interval) {
        return Err(AppError::Invalid("repeat every 1–999 periods".into()));
    }
    if let Some(day) = f.month_day {
        if !matches!(f.unit, FrequencyUnit::Month | FrequencyUnit::Year) {
            return Err(AppError::Invalid(
                "a day of the month applies only to monthly and yearly schedules".into(),
            ));
        }
        if !(day == -1 || (1..=31).contains(&day)) {
            return Err(AppError::Invalid(
                "the day of the month must be 1–31, or the last day".into(),
            ));
        }
    }
    if f.weekend.is_some() && f.unit == FrequencyUnit::Day {
        return Err(AppError::Invalid(
            "a daily schedule cannot move off weekends".into(),
        ));
    }
    Ok(())
}

fn recurrence_of(frequency: &Frequency, start: &str, end: Option<&str>) -> AppResult<Recurrence> {
    let start = Date::parse_input(start, "start date")?;
    let end = end.map(|e| Date::parse_input(e, "end date")).transpose()?;
    Ok(Recurrence::new(frequency, start, end))
}

/// The series of a stored schedule.
pub fn recurrence(s: &Schedule) -> AppResult<Recurrence> {
    recurrence_of(&s.frequency, &s.start_date, s.end_date.as_deref())
}

/// Check a schedule and return its name, frequency JSON and next date. The next date is snapped
/// forward onto the series (the first date on or after the one given, or after the start).
fn validate(input: &ScheduleInput) -> AppResult<(String, String, Option<String>)> {
    let name = clean_name(&input.name, "schedule name", 100)?;
    check_id(&input.account_id, "account")?;
    check_opt_id(input.transfer_account_id.as_deref(), "account")?;
    check_opt_id(input.payee_id.as_deref(), "payee")?;
    check_opt_id(input.category_id.as_deref(), "category")?;
    check_notes(&input.notes)?;
    check_frequency(&input.frequency)?;
    check_date(&input.start_date, "start date")?;
    if let Some(end) = &input.end_date {
        check_date(end, "end date")?;
        if *end < input.start_date {
            return Err(AppError::Invalid(
                "the end date is before the start date".into(),
            ));
        }
    }
    let wanted = input
        .next_date
        .clone()
        .unwrap_or_else(|| input.start_date.clone());
    check_date(&wanted, "next date")?;
    if input.transfer_account_id.as_deref() == Some(input.account_id.as_str()) {
        return Err(AppError::Invalid(
            "a transfer needs two different accounts".into(),
        ));
    }
    if input.amount.is_zero() {
        return Err(AppError::Invalid("enter an amount".into()));
    }
    if input.transfer_account_id.is_some() && !input.amount.is_negative() {
        return Err(AppError::Invalid(
            "a scheduled transfer moves money out of its account; enter it as money out".into(),
        ));
    }
    let series = recurrence_of(
        &input.frequency,
        &input.start_date,
        input.end_date.as_deref(),
    )?;
    if series
        .first_on_or_after(Date::parse_input(&input.start_date, "start date")?)
        .is_none()
    {
        return Err(AppError::Invalid(
            "this schedule has no dates between its start and end".into(),
        ));
    }
    let next = series
        .first_on_or_after(Date::parse_input(&wanted, "next date")?)
        .map(|d| d.to_string());
    let frequency =
        serde_json::to_string(&input.frequency).map_err(|e| AppError::Invalid(e.to_string()))?;
    Ok((name, frequency, next))
}

pub fn create(conn: &Connection, input: &ScheduleInput) -> AppResult<Schedule> {
    let (name, frequency, next) = validate(input)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO schedules (id, name, account_id, transfer_account_id, amount, payee_id,
                                category_id, notes, frequency, start_date, end_date, next_date,
                                auto_post, active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id,
            name,
            input.account_id,
            input.transfer_account_id,
            input.amount,
            input.payee_id,
            input.category_id,
            input.notes,
            frequency,
            input.start_date,
            input.end_date,
            next,
            input.auto_post,
            input.active
        ],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, input: &ScheduleInput) -> AppResult<Schedule> {
    check_id(id, "schedule")?;
    let (name, frequency, next) = validate(input)?;
    let changed = conn.execute(
        &format!(
            "UPDATE schedules SET name = ?2, account_id = ?3, transfer_account_id = ?4,
                    amount = ?5, payee_id = ?6, category_id = ?7, notes = ?8, frequency = ?9,
                    start_date = ?10, end_date = ?11, next_date = ?12, auto_post = ?13,
                    active = ?14, updated_at = {NOW}
              WHERE id = ?1"
        ),
        params![
            id,
            name,
            input.account_id,
            input.transfer_account_id,
            input.amount,
            input.payee_id,
            input.category_id,
            input.notes,
            frequency,
            input.start_date,
            input.end_date,
            next,
            input.auto_post,
            input.active
        ],
    )?;
    expect_changed(changed, "schedule", id)?;
    get(conn, id)
}

/// Delete a schedule. Transactions it posted stay and lose only the link.
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "schedule")?;
    let changed = conn.execute("DELETE FROM schedules WHERE id = ?1", [id])?;
    expect_changed(changed, "schedule", id)
}

// ---------------------------------------------------------------------- upcoming dates

/// One date of a schedule that is due, or will be.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub schedule_id: String,
    pub name: String,
    pub account_id: String,
    pub transfer_account_id: Option<String>,
    pub amount: Money,
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    /// The date of the series; post or skip it by this date.
    pub date: String,
    /// The day it is due: `date`, or moved off a weekend.
    pub due_date: String,
    /// Due before today and neither posted nor skipped.
    pub overdue: bool,
    pub auto_post: bool,
}

fn occurrence(s: &Schedule, nominal: Date, due: Date, today: Date) -> Occurrence {
    Occurrence {
        schedule_id: s.id.clone(),
        name: s.name.clone(),
        account_id: s.account_id.clone(),
        transfer_account_id: s.transfer_account_id.clone(),
        amount: s.amount,
        payee_id: s.payee_id.clone(),
        category_id: s.category_id.clone(),
        date: nominal.to_string(),
        due_date: due.to_string(),
        overdue: due < today,
        auto_post: s.auto_post,
    }
}

/// Every date of the active schedules from their next date until `until` (overdue ones
/// included), soonest first. At most 100 per schedule.
pub fn upcoming(conn: &Connection, today: Date, until: Date) -> AppResult<Vec<Occurrence>> {
    if until < today || today.days_until(until) > MAX_LOOKAHEAD_DAYS {
        return Err(AppError::Invalid(format!(
            "look ahead 0–{MAX_LOOKAHEAD_DAYS} days"
        )));
    }
    let mut out = Vec::new();
    for s in list(conn)? {
        let (true, Some(next)) = (s.active, s.next_date.as_deref()) else {
            continue;
        };
        let series = recurrence(&s)?;
        for (nominal, due) in series.dates_until(Date::parse_input(next, "next date")?, until, 100)
        {
            out.push(occurrence(&s, nominal, due, today));
        }
    }
    out.sort_by(|a, b| {
        (a.due_date.as_str(), a.name.as_str()).cmp(&(b.due_date.as_str(), b.name.as_str()))
    });
    Ok(out)
}

// ------------------------------------------------------------------- posting, skipping

/// Changes for one posting, made in the "Post now" sheet. Missing fields come from the
/// schedule.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct PostEdit {
    pub date: Option<String>,
    /// Signed like the schedule's amount (negative is money out).
    pub amount: Option<Money>,
    pub notes: Option<String>,
}

/// Check that `date` is the schedule's next date, and return the schedule and its series.
fn take_next(conn: &Connection, id: &str, date: &str) -> AppResult<(Schedule, Recurrence, Date)> {
    check_id(id, "schedule")?;
    check_date(date, "date")?;
    let s = get(conn, id)?;
    if !s.active {
        return Err(AppError::Conflict(
            "this schedule is paused; turn it on first".into(),
        ));
    }
    if s.next_date.as_deref() != Some(date) {
        return Err(AppError::Conflict(format!(
            "{date} of “{}” was already posted or skipped",
            s.name
        )));
    }
    let series = recurrence(&s)?;
    Ok((s, series, Date::parse_input(date, "date")?))
}

fn advance(conn: &Connection, s: &Schedule, series: &Recurrence, nominal: Date) -> AppResult<()> {
    let next = series.next_after(nominal).map(|d| d.to_string());
    conn.execute(
        &format!("UPDATE schedules SET next_date = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![s.id, next],
    )?;
    Ok(())
}

/// Write the transaction (or both sides of the transfer) for one date. Rules fill an empty
/// category and add tags on plain transactions.
fn write_posting(
    conn: &Connection,
    s: &Schedule,
    date: &str,
    edit: &PostEdit,
) -> AppResult<Vec<Transaction>> {
    let amount = edit.amount.unwrap_or(s.amount);
    if amount.is_zero() {
        return Err(AppError::Invalid("enter an amount".into()));
    }
    let notes = edit.notes.clone().unwrap_or_else(|| s.notes.clone());
    match &s.transfer_account_id {
        Some(to) => {
            if !amount.is_negative() {
                return Err(AppError::Invalid(
                    "a scheduled transfer moves money out of its account".into(),
                ));
            }
            let sides = transactions::create_transfer_in(
                conn,
                &TransferInput {
                    from_account_id: s.account_id.clone(),
                    to_account_id: to.clone(),
                    date: date.to_string(),
                    amount: amount.neg(),
                    to_amount: None,
                    rate: None,
                    payee_id: s.payee_id.clone(),
                    category_id: s.category_id.clone(),
                    notes,
                    cleared: ClearedState::Uncleared,
                    tag_ids: Vec::new(),
                    schedule_id: Some(s.id.clone()),
                },
            )?;
            Ok(sides.into())
        }
        None => {
            let mut input = TransactionInput {
                account_id: s.account_id.clone(),
                date: date.to_string(),
                amount,
                payee_id: s.payee_id.clone(),
                category_id: s.category_id.clone(),
                notes,
                cleared: ClearedState::Uncleared,
                tag_ids: Vec::new(),
                splits: Vec::new(),
                foreign: None,
                schedule_id: Some(s.id.clone()),
            };
            rules::fill_input(conn, &mut input)?;
            Ok(vec![transactions::create_in(conn, &input)?])
        }
    }
}

/// Post the schedule's next date (`date`) now, with the changes made in the sheet. The new
/// transaction is uncleared and dated on the due date unless the sheet changed it.
pub fn post(
    conn: &mut Connection,
    id: &str,
    date: &str,
    edit: &PostEdit,
) -> AppResult<Vec<Transaction>> {
    in_tx(conn, |tx| {
        let (s, series, nominal) = take_next(tx, id, date)?;
        let on = match &edit.date {
            Some(d) => {
                check_date(d, "date")?;
                d.clone()
            }
            None => series.due(nominal).to_string(),
        };
        let posted = write_posting(tx, &s, &on, edit)?;
        advance(tx, &s, &series, nominal)?;
        Ok(posted)
    })
}

/// Skip the schedule's next date (`date`) without posting it.
pub fn skip(conn: &mut Connection, id: &str, date: &str) -> AppResult<Schedule> {
    in_tx(conn, |tx| {
        let (s, series, nominal) = take_next(tx, id, date)?;
        advance(tx, &s, &series, nominal)?;
        get(tx, id)
    })
}

// --------------------------------------------------------------------------- auto-post

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Posted {
    pub schedule_id: String,
    pub name: String,
    pub date: String,
    pub amount: Money,
    pub transaction_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostFailure {
    pub schedule_id: String,
    pub name: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoPostResult {
    pub posted: Vec<Posted>,
    pub failed: Vec<PostFailure>,
    /// Today is before the last run: the clock was set back. Nothing was posted.
    pub clock_back: bool,
    /// Set (and nothing posted) when the last run was more than [`ASK_AFTER_DAYS`] ago and
    /// the user has not confirmed: how many transactions would be posted.
    pub needs_confirmation: Option<u32>,
    /// Days since the last run, when there was one.
    pub days_since_last_run: Option<i64>,
    /// A schedule had more missed dates than one run catches up; the rest post next time.
    pub capped: bool,
}

fn last_run(conn: &Connection) -> AppResult<Option<Date>> {
    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [LAST_AUTO_POST_KEY],
            |r| r.get(0),
        )
        .optional()?;
    Ok(value.as_deref().and_then(Date::parse))
}

/// A schedule with its series and the `(nominal, due)` dates it would post.
type DuePosts = (Schedule, Recurrence, Vec<(Date, Date)>);

/// The dates each auto-post schedule would post up to `today`.
fn due_auto(conn: &Connection, today: Date) -> AppResult<Vec<DuePosts>> {
    let mut out = Vec::new();
    for s in list(conn)? {
        let (true, true, Some(next)) = (s.active, s.auto_post, s.next_date.clone()) else {
            continue;
        };
        let series = recurrence(&s)?;
        let dates = series.dates_until(
            Date::parse_input(&next, "next date")?,
            today,
            CATCH_UP_LIMIT,
        );
        if !dates.is_empty() {
            out.push((s, series, dates));
        }
    }
    Ok(out)
}

/// Post every due date of the auto-post schedules up to `today` (the phone's date), each on
/// its due date. Each schedule is posted in its own SQL transaction: one that fails (for
/// example a transfer between currencies, which needs a rate) is reported and left due.
pub fn auto_post(
    conn: &mut Connection,
    today: Date,
    confirm_gap: bool,
) -> AppResult<AutoPostResult> {
    let mut result = AutoPostResult::default();
    let last = last_run(conn)?;
    if let Some(last) = last {
        let gap = last.days_until(today);
        result.days_since_last_run = Some(gap);
        if gap < 0 {
            result.clock_back = true;
            return Ok(result);
        }
        if gap > ASK_AFTER_DAYS && !confirm_gap {
            let count: usize = due_auto(conn, today)?.iter().map(|(_, _, d)| d.len()).sum();
            if count > 0 {
                result.needs_confirmation = Some(count as u32);
                return Ok(result);
            }
        }
    }
    for (s, series, dates) in due_auto(conn, today)? {
        result.capped |= dates.len() >= CATCH_UP_LIMIT;
        let outcome = in_tx(conn, |tx| {
            let mut posted = Vec::new();
            for (nominal, due) in &dates {
                let rows = write_posting(tx, &s, &due.to_string(), &PostEdit::default())?;
                posted.push(Posted {
                    schedule_id: s.id.clone(),
                    name: s.name.clone(),
                    date: due.to_string(),
                    amount: s.amount,
                    transaction_id: rows[0].id.clone(),
                });
                advance(tx, &s, &series, *nominal)?;
            }
            Ok(posted)
        });
        match outcome {
            Ok(posted) => result.posted.extend(posted),
            Err(e) => result.failed.push(PostFailure {
                schedule_id: s.id.clone(),
                name: s.name.clone(),
                error: e.to_string(),
            }),
        }
    }
    super::kv_set(
        conn,
        super::Namespace::Settings,
        LAST_AUTO_POST_KEY,
        &today.to_string(),
    )?;
    if !result.posted.is_empty() {
        meta::audit(
            conn,
            "auto_post",
            &format!("{} scheduled transaction(s) posted", result.posted.len()),
        )?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::transactions::tests::{account, m};
    use crate::database::test_conn;

    fn input(account_id: &str) -> ScheduleInput {
        ScheduleInput {
            name: "Rent".into(),
            account_id: account_id.into(),
            transfer_account_id: None,
            amount: m(-2_500_000),
            payee_id: None,
            category_id: None,
            notes: String::new(),
            frequency: Frequency {
                unit: FrequencyUnit::Month,
                interval: 1,
                month_day: Some(-1),
                weekend: None,
            },
            start_date: "2026-01-31".into(),
            end_date: None,
            next_date: None,
            auto_post: false,
            active: true,
        }
    }

    #[test]
    fn crud_and_validation() {
        let conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let s = create(&conn, &input(&bank)).unwrap();
        assert_eq!(
            s.next_date.as_deref(),
            Some("2026-01-31"),
            "defaults to the start date"
        );
        assert_eq!(s.frequency.month_day, Some(-1));

        let mut changed = input(&bank);
        changed.frequency = Frequency {
            unit: FrequencyUnit::Week,
            interval: 2,
            month_day: None,
            weekend: None,
        };
        changed.end_date = Some("2026-12-31".into());
        let s2 = update(&conn, &s.id, &changed).unwrap();
        assert_eq!(s2.frequency.unit, FrequencyUnit::Week);

        let mut bad = input(&bank);
        bad.frequency.interval = 0;
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        let mut bad = input(&bank);
        bad.frequency = Frequency {
            unit: FrequencyUnit::Day,
            interval: 1,
            month_day: Some(5),
            weekend: None,
        };
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        let mut bad = input(&bank);
        bad.frequency.month_day = Some(32);
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        let mut bad = input(&bank);
        bad.end_date = Some("2025-12-31".into());
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        let mut bad = input(&bank);
        bad.transfer_account_id = Some(bank.clone());
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        assert!(
            matches!(create(&conn, &input(&new_id())), Err(AppError::Conflict(_))),
            "unknown account"
        );
        assert!(serde_json::from_str::<Frequency>(r#"{"unit":"hour","interval":1}"#).is_err());

        delete(&conn, &s.id).unwrap();
        assert!(list(&conn).unwrap().is_empty());
    }
}

#[cfg(test)]
mod posting_tests {
    use super::*;
    use crate::database::repo::rules as rule_repo;
    use crate::database::repo::transactions::tests::{account, category, m};
    use crate::database::test_conn;
    use crate::models::{MatchMode, RuleAction, RuleCondition, RuleInput, TextOp, WeekendShift};

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    fn monthly(name: &str, account_id: &str, amount: i64, start: &str) -> ScheduleInput {
        ScheduleInput {
            name: name.into(),
            account_id: account_id.into(),
            transfer_account_id: None,
            amount: m(amount),
            payee_id: None,
            category_id: None,
            notes: String::new(),
            frequency: Frequency {
                unit: FrequencyUnit::Month,
                interval: 1,
                month_day: None,
                weekend: None,
            },
            start_date: start.into(),
            end_date: None,
            next_date: None,
            auto_post: false,
            active: true,
        }
    }

    fn count_posted(conn: &Connection, schedule_id: &str) -> i64 {
        conn.query_row(
            "SELECT count(*) FROM transactions WHERE schedule_id = ?1",
            [schedule_id],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn next_date_snaps_onto_the_series() {
        let conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let mut input = monthly("Rent", &bank, -100, "2026-01-10");
        input.frequency.month_day = Some(5);
        let s = create(&conn, &input).unwrap();
        assert_eq!(s.next_date.as_deref(), Some("2026-02-05"));
        input.next_date = Some("2026-03-01".into());
        let s = update(&conn, &s.id, &input).unwrap();
        assert_eq!(s.next_date.as_deref(), Some("2026-03-05"));
        input.next_date = Some("2026-07-06".into());
        input.end_date = Some("2026-06-30".into());
        let s = update(&conn, &s.id, &input).unwrap();
        assert_eq!(s.next_date, None, "past the end: finished");

        let mut bad = monthly("x", &bank, 0, "2026-01-10");
        assert!(
            matches!(create(&conn, &bad), Err(AppError::Invalid(_))),
            "zero"
        );
        bad.amount = m(-1);
        bad.frequency.unit = FrequencyUnit::Day;
        bad.frequency.weekend = Some(WeekendShift::After);
        assert!(
            matches!(create(&conn, &bad), Err(AppError::Invalid(_))),
            "daily weekend shift"
        );
        let savings = account(&conn, "Savings", "INR", true);
        let mut t = monthly("Save", &bank, 500, "2026-01-10");
        t.transfer_account_id = Some(savings);
        assert!(
            matches!(create(&conn, &t), Err(AppError::Invalid(_))),
            "transfer as money in"
        );
        let mut none = monthly("x", &bank, -1, "2026-01-10");
        none.frequency.month_day = Some(5);
        none.end_date = Some("2026-01-31".into());
        assert!(
            matches!(create(&conn, &none), Err(AppError::Invalid(_))),
            "no dates at all"
        );
    }

    #[test]
    fn upcoming_post_skip_and_no_double_post() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let s = create(&conn, &monthly("Rent", &bank, -2_500_000, "2026-10-31")).unwrap();
        let today = d("2026-12-19");
        let list = upcoming(&conn, today, d("2027-01-19")).unwrap();
        let dates: Vec<(&str, bool)> = list.iter().map(|o| (o.date.as_str(), o.overdue)).collect();
        assert_eq!(
            dates,
            [
                ("2026-10-31", true),
                ("2026-11-30", true),
                ("2026-12-31", false)
            ]
        );
        assert!(
            upcoming(&conn, today, d("2026-12-18")).is_err(),
            "until before today"
        );
        assert!(upcoming(&conn, today, d("2028-12-31")).is_err(), "too far");

        let posted = post(&mut conn, &s.id, "2026-10-31", &PostEdit::default()).unwrap();
        assert_eq!(posted.len(), 1);
        assert_eq!(posted[0].date, "2026-10-31");
        assert_eq!(posted[0].amount, m(-2_500_000));
        assert_eq!(posted[0].schedule_id.as_deref(), Some(s.id.as_str()));
        assert_eq!(posted[0].cleared, ClearedState::Uncleared);
        assert_eq!(
            get(&conn, &s.id).unwrap().next_date.as_deref(),
            Some("2026-11-30")
        );
        assert!(
            matches!(
                post(&mut conn, &s.id, "2026-10-31", &PostEdit::default()),
                Err(AppError::Conflict(_))
            ),
            "the same date twice"
        );
        assert!(
            matches!(
                skip(&mut conn, &s.id, "2026-12-31"),
                Err(AppError::Conflict(_))
            ),
            "not the next date"
        );
        let skipped = skip(&mut conn, &s.id, "2026-11-30").unwrap();
        assert_eq!(skipped.next_date.as_deref(), Some("2026-12-31"));
        assert_eq!(count_posted(&conn, &s.id), 1, "skipping posts nothing");

        // A bill that changes: the sheet's amount, date and notes win.
        let edit = PostEdit {
            date: Some("2027-01-02".into()),
            amount: Some(m(-2_612_345)),
            notes: Some("with maintenance".into()),
        };
        let posted = post(&mut conn, &s.id, "2026-12-31", &edit).unwrap();
        assert_eq!(
            (
                posted[0].date.as_str(),
                posted[0].amount,
                posted[0].notes.as_str()
            ),
            ("2027-01-02", m(-2_612_345), "with maintenance")
        );
        assert_eq!(
            get(&conn, &s.id).unwrap().next_date.as_deref(),
            Some("2027-01-31")
        );

        let mut paused = monthly("Gym", &bank, -100, "2026-12-01");
        paused.active = false;
        let paused = create(&conn, &paused).unwrap();
        assert!(matches!(
            post(&mut conn, &paused.id, "2026-12-01", &PostEdit::default()),
            Err(AppError::Conflict(_))
        ));
        assert!(
            upcoming(&conn, today, d("2027-01-19"))
                .unwrap()
                .iter()
                .all(|o| o.schedule_id != paused.id),
            "paused schedules are not listed"
        );
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn weekend_shift_moves_the_posting_date_only() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let mut input = monthly("EMI", &bank, -1_000_000, "2026-12-19");
        input.frequency.weekend = Some(WeekendShift::After);
        let s = create(&conn, &input).unwrap();
        let list = upcoming(&conn, d("2026-12-18"), d("2026-12-31")).unwrap();
        assert_eq!(
            (list[0].date.as_str(), list[0].due_date.as_str()),
            ("2026-12-19", "2026-12-21")
        );
        let posted = post(&mut conn, &s.id, "2026-12-19", &PostEdit::default()).unwrap();
        assert_eq!(posted[0].date, "2026-12-21", "posted on the Monday");
        assert_eq!(
            get(&conn, &s.id).unwrap().next_date.as_deref(),
            Some("2027-01-19")
        );
    }

    #[test]
    fn scheduled_transfer_posts_both_sides() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let savings = account(&conn, "Savings", "INR", true);
        let mut input = monthly("Save", &bank, -500_000, "2026-12-01");
        input.transfer_account_id = Some(savings.clone());
        let s = create(&conn, &input).unwrap();
        let sides = post(&mut conn, &s.id, "2026-12-01", &PostEdit::default()).unwrap();
        assert_eq!(sides.len(), 2);
        assert_eq!(
            (sides[0].amount, sides[1].amount),
            (m(-500_000), m(500_000))
        );
        assert_eq!(sides[1].account_id, savings);
        assert!(
            sides
                .iter()
                .all(|t| t.schedule_id.as_deref() == Some(s.id.as_str()))
        );
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn rules_fill_a_scheduled_posting() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let bills = category(&conn, 4);
        rule_repo::create(
            &conn,
            &RuleInput {
                name: "Power".into(),
                enabled: true,
                match_mode: MatchMode::All,
                conditions: vec![RuleCondition::Notes {
                    op: TextOp::Contains,
                    value: "electricity".into(),
                }],
                actions: vec![RuleAction::SetCategory {
                    category_id: bills.clone(),
                }],
            },
        )
        .unwrap();
        let mut input = monthly("Power", &bank, -300_000, "2026-12-05");
        input.notes = "Electricity bill".into();
        let s = create(&conn, &input).unwrap();
        let posted = post(&mut conn, &s.id, "2026-12-05", &PostEdit::default()).unwrap();
        assert_eq!(posted[0].category_id.as_deref(), Some(bills.as_str()));
    }

    #[test]
    fn auto_post_catches_up_and_guards_the_clock() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let mut rent = monthly("Rent", &bank, -2_500_000, "2026-09-30");
        rent.auto_post = true;
        let rent = create(&conn, &rent).unwrap();
        let manual = create(&conn, &monthly("Power", &bank, -300_000, "2026-09-01")).unwrap();

        let r = auto_post(&mut conn, d("2026-12-19"), false).unwrap();
        let dates: Vec<&str> = r.posted.iter().map(|p| p.date.as_str()).collect();
        assert_eq!(
            dates,
            ["2026-09-30", "2026-10-30", "2026-11-30"],
            "each on its own date"
        );
        assert!(r.failed.is_empty() && !r.clock_back && !r.capped);
        assert_eq!(r.days_since_last_run, None, "first run");
        assert_eq!(
            get(&conn, &rent.id).unwrap().next_date.as_deref(),
            Some("2026-12-30")
        );
        assert_eq!(count_posted(&conn, &manual.id), 0, "not auto-post");

        // The same day again posts nothing.
        let again = auto_post(&mut conn, d("2026-12-19"), false).unwrap();
        assert!(again.posted.is_empty());
        assert_eq!(again.days_since_last_run, Some(0));

        // The clock set back: nothing happens and the last run is kept.
        let back = auto_post(&mut conn, d("2026-12-01"), false).unwrap();
        assert!(back.clock_back && back.posted.is_empty());
        assert_eq!(last_run(&conn).unwrap(), Some(d("2026-12-19")));

        // Months later: ask first.
        let later = d("2027-03-15");
        let ask = auto_post(&mut conn, later, false).unwrap();
        assert_eq!(ask.needs_confirmation, Some(3), "Dec 30, Jan 30, Feb 28");
        assert!(ask.posted.is_empty());
        assert_eq!(count_posted(&conn, &rent.id), 3);
        let go = auto_post(&mut conn, later, true).unwrap();
        assert_eq!(go.posted.len(), 3);
        assert_eq!(go.posted[2].date, "2027-02-28");
        assert_eq!(count_posted(&conn, &rent.id), 6);
        let audits: i64 = conn
            .query_row(
                "SELECT count(*) FROM audit_log WHERE action = 'auto_post'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(audits, 2);
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn auto_post_keeps_going_when_one_schedule_fails() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let usd = account(&conn, "Wallet", "USD", true);
        let mut fx = monthly("To USD", &bank, -100_000, "2026-12-01");
        fx.transfer_account_id = Some(usd);
        fx.auto_post = true;
        let fx = create(&conn, &fx).unwrap();
        let mut rent = monthly("Rent", &bank, -2_500_000, "2026-12-01");
        rent.auto_post = true;
        create(&conn, &rent).unwrap();
        let r = auto_post(&mut conn, d("2026-12-19"), false).unwrap();
        assert_eq!(r.posted.len(), 1);
        assert_eq!(r.failed.len(), 1);
        assert_eq!(r.failed[0].schedule_id, fx.id);
        assert_eq!(
            get(&conn, &fx.id).unwrap().next_date.as_deref(),
            Some("2026-12-01"),
            "left due"
        );
        assert_eq!(count_posted(&conn, &fx.id), 0, "nothing half-written");
    }

    #[test]
    fn auto_post_catch_up_is_capped() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let mut daily = monthly("Milk", &bank, -5_000, "2025-11-01");
        daily.frequency.unit = FrequencyUnit::Day;
        daily.auto_post = true;
        let daily = create(&conn, &daily).unwrap();
        let r = auto_post(&mut conn, d("2026-12-19"), false).unwrap();
        assert_eq!(r.posted.len(), CATCH_UP_LIMIT);
        assert!(r.capped);
        let next = r.posted.last().unwrap().date.clone();
        assert_eq!(next, "2026-11-01");
        assert_eq!(
            get(&conn, &daily.id).unwrap().next_date.as_deref(),
            Some("2026-11-02")
        );
    }
}
