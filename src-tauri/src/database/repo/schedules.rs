//! Recurring transaction templates (bills, salary). The date maths, the upcoming list and
//! posting arrive in Phase 6; this module stores and validates them.

use rusqlite::{Connection, Row, params};

use super::{NOW, check_notes, clean_name, expect_changed, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_date, check_id, check_opt_id, new_id};
use crate::models::{Frequency, FrequencyUnit, Schedule, ScheduleInput};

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
    Ok(())
}

/// Check a schedule and return its name, frequency JSON and next date.
fn validate(input: &ScheduleInput) -> AppResult<(String, String, String)> {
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
    let next = input
        .next_date
        .clone()
        .unwrap_or_else(|| input.start_date.clone());
    check_date(&next, "next date")?;
    if input.transfer_account_id.as_deref() == Some(input.account_id.as_str()) {
        return Err(AppError::Invalid(
            "a transfer needs two different accounts".into(),
        ));
    }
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
