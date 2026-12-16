//! Envelope budget amounts: what is assigned to each category in a month (base currency).
//! The budget maths (activity, available, "To budget") arrives in Phase 7.

use rusqlite::{Connection, params};

use super::NOW;
use crate::error::AppResult;
use crate::ids::{check_id, check_month};
use crate::models::BudgetEntry;

pub fn month(conn: &Connection, month: &str) -> AppResult<Vec<BudgetEntry>> {
    check_month(month)?;
    let mut stmt = conn.prepare(
        "SELECT month, category_id, assigned, rollover FROM budget_months
          WHERE month = ?1 ORDER BY category_id",
    )?;
    let rows = stmt.query_map([month], |r| {
        Ok(BudgetEntry {
            month: r.get(0)?,
            category_id: r.get(1)?,
            assigned: r.get(2)?,
            rollover: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Set the amount assigned to a category in a month, replacing any earlier value.
pub fn set(conn: &Connection, entry: &BudgetEntry) -> AppResult<BudgetEntry> {
    check_month(&entry.month)?;
    check_id(&entry.category_id, "category")?;
    conn.execute(
        &format!(
            "INSERT INTO budget_months (month, category_id, assigned, rollover)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (month, category_id)
             DO UPDATE SET assigned = excluded.assigned, rollover = excluded.rollover,
                           updated_at = {NOW}"
        ),
        params![
            entry.month,
            entry.category_id,
            entry.assigned,
            entry.rollover
        ],
    )?;
    Ok(entry.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::categories;
    use crate::database::repo::transactions::tests::{category, m};
    use crate::database::test_conn;
    use crate::error::AppError;
    use crate::ids::new_id;

    #[test]
    fn assign_replace_and_cascade() {
        let conn = test_conn();
        let groceries = category(&conn, 4);
        let entry = BudgetEntry {
            month: "2026-03".into(),
            category_id: groceries.clone(),
            assigned: m(800_000),
            rollover: true,
        };
        set(&conn, &entry).unwrap();
        set(
            &conn,
            &BudgetEntry {
                assigned: m(900_000),
                rollover: false,
                ..entry.clone()
            },
        )
        .unwrap();
        let rows = month(&conn, "2026-03").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].assigned.minor(), rows[0].rollover),
            (900_000, false)
        );
        assert!(month(&conn, "2026-04").unwrap().is_empty());

        assert!(matches!(
            set(
                &conn,
                &BudgetEntry {
                    month: "2026-13".into(),
                    ..entry.clone()
                }
            ),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            set(
                &conn,
                &BudgetEntry {
                    category_id: new_id(),
                    ..entry.clone()
                }
            ),
            Err(AppError::Conflict(_))
        ));

        categories::delete(&conn, &groceries).unwrap();
        assert!(
            month(&conn, "2026-03").unwrap().is_empty(),
            "amounts go with the category"
        );
    }
}
