//! Envelope budget: the amounts assigned to each category in a month (base currency) and the
//! month view built from them and the ledger (Phase 7), and the optional overall monthly
//! budget (D27). The maths is in `services::budget`.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::Serialize;

use super::{NOW, currencies, in_tx};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, check_month};
use crate::models::BudgetEntry;
use crate::money::Money;
use crate::services::budget::{self as maths, BudgetMonth, MonthInput, MonthlyBudgetMonth};
use crate::services::fx::{Missing, RateBook, convert_or_count};

/// The most months [`monthly_history`] returns at once.
pub const MAX_HISTORY_MONTHS: u32 = 120;

/// Income received in the month shown, by category (`None`: starting balances of budget
/// accounts opened that month).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeLine {
    pub category_id: Option<String>,
    pub amount: Money,
}

/// The budget screen for one month, every amount in the base currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    pub currency: String,
    pub decimals: u8,
    #[serde(flatten)]
    pub budget: BudgetMonth,
    /// The overall monthly budget for the month shown, when one is on (D27).
    pub monthly: Option<MonthlyBudgetMonth>,
    pub income_lines: Vec<IncomeLine>,
    /// Budget-account transactions this month with no category: they count nowhere.
    pub uncategorized_count: u32,
    pub uncategorized_amount: Money,
    /// Amounts in another currency with no rate on or before their date (D23), left out.
    pub missing_rates: u32,
    pub missing_currencies: Vec<String>,
}

/// The overall monthly budget over several months, for the chart (D27).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyBudgetHistory {
    pub currency: String,
    pub decimals: u8,
    /// The amount in force in the last month asked for (`None`: the monthly budget is off).
    pub amount: Option<Money>,
    /// Every month asked for in which the monthly budget was on, oldest first.
    pub months: Vec<MonthlyBudgetMonth>,
    pub missing_rates: u32,
    pub missing_currencies: Vec<String>,
}

/// The last day of `YYYY-MM` as `YYYY-MM-31` works for text comparison of dates.
fn month_end(month: &str) -> String {
    format!("{month}-31")
}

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

/// The month view: assigned, activity and available per expense category, income, and
/// "To budget", worked out from every earlier month. Only budget (on-budget) accounts count.
pub fn view(conn: &Connection, month: &str) -> AppResult<BudgetView> {
    check_month(month)?;
    let book = currencies::rate_book(conn)?;
    let end = month_end(month);
    let mut missing = Missing::default();
    let mut income_lines: BTreeMap<Option<String>, Money> = BTreeMap::new();

    let expense: Vec<String> = conn
        .prepare(
            "SELECT c.id FROM categories c JOIN category_groups g ON g.id = c.group_id
              WHERE g.kind = 'expense' ORDER BY g.sort_order, c.sort_order, c.name",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;

    let months = ledger_months(conn, &book, &mut missing, month, &mut income_lines)?;

    // This month's budget-account rows with no category: neither income nor spending. A
    // transfer between two budget accounts has no category and is left out.
    let mut uncategorized_count = 0_u32;
    let mut uncategorized_amount = Money::ZERO;
    let mut stmt = conn.prepare(
        "SELECT t.date, a.currency, sum(t.amount), count(*)
           FROM transactions t JOIN accounts a ON a.id = t.account_id
          WHERE a.on_budget = 1 AND t.is_parent = 0 AND t.category_id IS NULL
            AND t.date BETWEEN ?1 AND ?2
            AND (t.transfer_id IS NULL OR EXISTS (
                   SELECT 1 FROM transactions o JOIN accounts oa ON oa.id = o.account_id
                    WHERE o.transfer_id = t.transfer_id AND o.id <> t.id AND oa.on_budget = 0))
          GROUP BY t.date, a.currency",
    )?;
    let rows = stmt.query_map(params![format!("{month}-01"), end], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, u32>(3)?,
        ))
    })?;
    for row in rows {
        let (date, currency, sum, n) = row?;
        uncategorized_count += n;
        if let Some(amount) =
            convert_or_count(&book, &mut missing, Money::new(sum)?, &currency, &date, n)?
        {
            uncategorized_amount = uncategorized_amount.checked_add(amount)?;
        }
    }

    let budget = maths::compute(&expense, &months, month)?;
    let monthly = maths::monthly(
        &monthly_amounts(conn, month)?,
        &spent_by_month(&months)?,
        month,
        month,
    )?
    .pop();
    Ok(BudgetView {
        currency: book.base().to_string(),
        decimals: book.base_decimals(),
        budget,
        monthly,
        income_lines: income_lines
            .into_iter()
            .map(|(category_id, amount)| IncomeLine {
                category_id,
                amount,
            })
            .collect(),
        uncategorized_count,
        uncategorized_amount,
        missing_rates: missing.count,
        missing_currencies: missing.currency_list(),
    })
}

/// Every month up to `month` as the budget maths needs it: amounts assigned, rollover
/// settings, income (with starting balances) and expense activity on budget accounts, in the
/// base currency. Income of `month` itself is also added to `income_lines` by category.
fn ledger_months(
    conn: &Connection,
    book: &RateBook,
    missing: &mut Missing,
    month: &str,
    income_lines: &mut BTreeMap<Option<String>, Money>,
) -> AppResult<BTreeMap<String, MonthInput>> {
    let end = month_end(month);
    let mut months: BTreeMap<String, MonthInput> = BTreeMap::new();

    // Amounts assigned and rollover settings, every month up to the one shown.
    let mut stmt = conn.prepare(
        "SELECT month, category_id, assigned, rollover FROM budget_months WHERE month <= ?1",
    )?;
    let rows = stmt.query_map([month], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Money>(2)?,
            r.get::<_, bool>(3)?,
        ))
    })?;
    for row in rows {
        let (m, category, assigned, rollover) = row?;
        let slot = months.entry(m).or_default();
        slot.assigned.insert(category.clone(), assigned);
        slot.rollover.insert(category, rollover);
    }

    // Categorised activity on budget accounts (split parts, not their parent; a transfer to
    // or from an off-budget account carries its category). Grouped by day and currency so a
    // foreign amount is converted at that day's rate.
    let mut stmt = conn.prepare(
        "SELECT t.date, t.category_id, g.kind, a.currency, sum(t.amount), count(*)
           FROM transactions t
           JOIN accounts a ON a.id = t.account_id
           JOIN categories c ON c.id = t.category_id
           JOIN category_groups g ON g.id = c.group_id
          WHERE a.on_budget = 1 AND t.is_parent = 0 AND t.date <= ?1
          GROUP BY t.date, t.category_id, a.currency",
    )?;
    let rows = stmt.query_map([&end], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, u32>(5)?,
        ))
    })?;
    for row in rows {
        let (date, category, kind, currency, sum, n) = row?;
        let Some(amount) = convert_or_count(book, missing, Money::new(sum)?, &currency, &date, n)?
        else {
            continue;
        };
        let m = date[..7].to_string();
        let slot = months.entry(m.clone()).or_default();
        if kind == "income" {
            slot.income = slot.income.checked_add(amount)?;
            if m == month {
                let line = income_lines.entry(Some(category)).or_default();
                *line = line.checked_add(amount)?;
            }
        } else {
            let a = slot.activity.entry(category).or_default();
            *a = a.checked_add(amount)?;
        }
    }

    // Starting balances of budget accounts are money to budget in the month they open.
    let mut stmt = conn.prepare(
        "SELECT opening_date, currency, opening_balance FROM accounts
          WHERE on_budget = 1 AND opening_balance <> 0 AND opening_date <= ?1",
    )?;
    let rows = stmt.query_map([&end], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Money>(2)?,
        ))
    })?;
    for row in rows {
        let (date, currency, opening) = row?;
        let Some(amount) = convert_or_count(book, missing, opening, &currency, &date, 1)? else {
            continue;
        };
        let m = date[..7].to_string();
        let slot = months.entry(m.clone()).or_default();
        slot.income = slot.income.checked_add(amount)?;
        if m == month {
            let line = income_lines.entry(None).or_default();
            *line = line.checked_add(amount)?;
        }
    }

    Ok(months)
}

/// What was spent in each month: expense activity on budget accounts, a refund lowering it.
fn spent_by_month(months: &BTreeMap<String, MonthInput>) -> AppResult<BTreeMap<String, Money>> {
    let mut out = BTreeMap::new();
    for (month, input) in months {
        out.insert(
            month.clone(),
            Money::sum(input.activity.values().copied())?.neg(),
        );
    }
    Ok(out)
}

/// The monthly budget amounts set on or before `month`, by the month they apply from.
fn monthly_amounts(conn: &Connection, month: &str) -> AppResult<BTreeMap<String, Money>> {
    let mut stmt =
        conn.prepare("SELECT from_month, amount FROM monthly_budget WHERE from_month <= ?1")?;
    let rows = stmt.query_map([month], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Set the overall monthly budget from `month` on: `None` (or 0) turns it off from that month.
/// Earlier months keep the amount they had.
pub fn set_monthly(conn: &Connection, month: &str, amount: Option<Money>) -> AppResult<()> {
    check_month(month)?;
    let amount = amount.unwrap_or_default();
    if amount.is_negative() {
        return Err(AppError::Invalid(
            "the monthly budget cannot be negative".into(),
        ));
    }
    conn.execute(
        &format!(
            "INSERT INTO monthly_budget (from_month, amount) VALUES (?1, ?2)
             ON CONFLICT (from_month) DO UPDATE SET amount = excluded.amount, updated_at = {NOW}"
        ),
        params![month, amount],
    )?;
    Ok(())
}

/// The overall monthly budget for the `count` months ending with `to` (D27).
pub fn monthly_history(conn: &Connection, to: &str, count: u32) -> AppResult<MonthlyBudgetHistory> {
    check_month(to)?;
    if !(1..=MAX_HISTORY_MONTHS).contains(&count) {
        return Err(AppError::Invalid(format!(
            "ask for 1 to {MAX_HISTORY_MONTHS} months"
        )));
    }
    let mut from = to.to_string();
    for _ in 1..count {
        from = maths::previous_month(&from)?;
    }
    let book = currencies::rate_book(conn)?;
    let mut missing = Missing::default();
    let months = ledger_months(conn, &book, &mut missing, to, &mut BTreeMap::new())?;
    let amounts = monthly_amounts(conn, to)?;
    let amount = amounts
        .values()
        .next_back()
        .copied()
        .filter(|a| !a.is_zero());
    Ok(MonthlyBudgetHistory {
        currency: book.base().to_string(),
        decimals: book.base_decimals(),
        amount,
        months: maths::monthly(&amounts, &spent_by_month(&months)?, &from, to)?,
        missing_rates: missing.count,
        missing_currencies: missing.currency_list(),
    })
}

/// Copy last month's assigned amounts into `month` for every category that has nothing
/// assigned there yet. Amounts already entered are kept. Returns how many were copied.
pub fn copy_last_month(conn: &mut Connection, month: &str) -> AppResult<u32> {
    check_month(month)?;
    let previous = maths::previous_month(month)?;
    in_tx(conn, |tx| {
        let changed = tx.execute(
            &format!(
                "INSERT INTO budget_months (month, category_id, assigned, rollover)
                 SELECT ?1, p.category_id, p.assigned, coalesce(cur.rollover, p.rollover)
                   FROM budget_months p
                   LEFT JOIN budget_months cur ON cur.month = ?1 AND cur.category_id = p.category_id
                  WHERE p.month = ?2 AND p.assigned <> 0 AND coalesce(cur.assigned, 0) = 0
                 ON CONFLICT (month, category_id)
                 DO UPDATE SET assigned = excluded.assigned, updated_at = {NOW}"
            ),
            params![month, previous],
        )?;
        Ok(changed as u32)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::categories;
    use crate::database::repo::transactions::tests::{category, m};
    use crate::database::test_conn;
    use crate::error::AppError;
    use crate::ids::new_id;

    fn assign(conn: &Connection, month: &str, category: &str, amount: i64) {
        set(
            conn,
            &BudgetEntry {
                month: month.into(),
                category_id: category.into(),
                assigned: m(amount),
                rollover: true,
            },
        )
        .unwrap();
    }

    /// The month view against a hand-computed ledger: two months, a split, a foreign account
    /// with a rate, one without, an uncategorised row and a transfer between budget accounts.
    #[test]
    fn month_view_matches_hand_computed_ledger() {
        use crate::database::repo::transactions::tests::{account, plain, transfer};
        use crate::database::repo::{accounts, transactions};
        use crate::models::{ExchangeRateInput, SplitInput};
        use crate::money::Rate;

        let mut conn = test_conn();
        let salary = category(&conn, 0);
        let rent = category(&conn, 4);
        let groceries = category(&conn, 9);
        let mut bank_input = accounts::tests::input("Bank", "INR", true);
        bank_input.opening_balance = m(1_000_000);
        let bank = accounts::create(&conn, &bank_input).unwrap().id;
        let cash = account(&conn, "Cash", "INR", true);
        let usd = account(&conn, "USD card", "USD", true);
        let eur = account(&conn, "EUR cash", "EUR", true);
        currencies::set_rate(
            &mut conn,
            &ExchangeRateInput {
                from_currency: "USD".into(),
                to_currency: None,
                date: "2026-01-01".into(),
                rate: Rate::parse("83.20").unwrap(),
            },
        )
        .unwrap();
        let with = |mut t: crate::models::TransactionInput, c: &str| {
            t.category_id = Some(c.to_string());
            t
        };
        for t in [
            with(plain(&bank, "2026-01-01", 5_000_000), &salary),
            with(plain(&bank, "2026-01-05", -650_000), &groceries),
            with(plain(&usd, "2026-01-15", -1_000), &groceries), // $10 = ₹832.00
            with(plain(&eur, "2026-01-20", -500), &groceries),   // no EUR rate
            plain(&bank, "2026-01-12", -25_000),                 // no category
            with(plain(&bank, "2026-02-03", -300_000), &groceries),
        ] {
            transactions::create(&mut conn, &t).unwrap();
        }
        let mut split = plain(&bank, "2026-01-10", -100_000);
        split.splits = vec![
            SplitInput {
                amount: m(-60_000),
                category_id: Some(groceries.clone()),
                payee_id: None,
                notes: String::new(),
            },
            SplitInput {
                amount: m(-40_000),
                category_id: Some(rent.clone()),
                payee_id: None,
                notes: String::new(),
            },
        ];
        transactions::create(&mut conn, &split).unwrap();
        let mut move_cash = transfer(&bank, &cash, 200_000);
        move_cash.date = "2026-01-08".into();
        transactions::create_transfer(&mut conn, &move_cash).unwrap();
        assign(&conn, "2026-01", &groceries, 800_000);
        assign(&conn, "2026-02", &groceries, 500_000);
        set_monthly(&conn, "2026-01", Some(m(1_000_000))).unwrap();

        let jan = view(&conn, "2026-01").unwrap();
        assert_eq!(jan.currency, "INR");
        assert_eq!(
            jan.budget.income.minor(),
            6_000_000,
            "salary + opening balance"
        );
        assert_eq!(jan.budget.to_budget.minor(), 5_200_000);
        let line = |v: &BudgetView, c: &str| {
            let l = v.budget.lines.iter().find(|l| l.category_id == c).unwrap();
            [
                l.carried.minor(),
                l.assigned.minor(),
                l.activity.minor(),
                l.available.minor(),
            ]
        };
        // −6,500 − 832 (USD) − 600 (split part) = −7,932.00
        assert_eq!(line(&jan, &groceries), [0, 800_000, -793_200, 6_800]);
        assert_eq!(line(&jan, &rent), [0, 0, -40_000, -40_000]);
        // Nothing was assigned to rent: its spending is not an overspend (D27).
        assert_eq!(jan.budget.overspent, 0);
        assert!(
            !jan.budget
                .lines
                .iter()
                .find(|l| l.category_id == rent)
                .unwrap()
                .budgeted
        );
        let jan_monthly = jan.monthly.clone().unwrap();
        assert_eq!(
            [
                jan_monthly.carried,
                jan_monthly.available,
                jan_monthly.spent,
                jan_monthly.left
            ]
            .map(Money::minor),
            [0, 1_000_000, 833_200, 166_800],
            "groceries 7,932 + rent 400"
        );
        assert_eq!(
            (jan.missing_rates, jan.missing_currencies.clone()),
            (1, vec!["EUR".to_string()])
        );
        assert_eq!(
            (jan.uncategorized_count, jan.uncategorized_amount.minor()),
            (1, -25_000),
            "the transfer between budget accounts is not uncategorised"
        );
        assert_eq!(
            jan.income_lines,
            vec![
                IncomeLine {
                    category_id: None,
                    amount: m(1_000_000)
                },
                IncomeLine {
                    category_id: Some(salary.clone()),
                    amount: m(5_000_000)
                },
            ]
        );

        let feb = view(&conn, "2026-02").unwrap();
        assert_eq!(line(&feb, &groceries), [6_800, 500_000, -300_000, 206_800]);
        // Rent's unbudgeted spending came out of February's To budget.
        assert_eq!(line(&feb, &rent), [0, 0, 0, 0]);
        assert_eq!(feb.budget.to_budget.minor(), 4_660_000);
        assert_eq!(feb.budget.carried_to_budget.minor(), 5_160_000);
        assert_eq!(feb.uncategorized_count, 0);
        let feb_monthly = feb.monthly.clone().unwrap();
        assert_eq!(
            [
                feb_monthly.carried,
                feb_monthly.available,
                feb_monthly.spent,
                feb_monthly.left
            ]
            .map(Money::minor),
            [166_800, 1_166_800, 300_000, 866_800]
        );
        let history = monthly_history(&conn, "2026-02", 3).unwrap();
        assert_eq!(history.amount, Some(m(1_000_000)));
        assert_eq!(history.months, vec![jan_monthly.clone(), feb_monthly]);
        // Turned off from March: earlier months keep it.
        set_monthly(&conn, "2026-03", None).unwrap();
        assert!(view(&conn, "2026-03").unwrap().monthly.is_none());
        let history = monthly_history(&conn, "2026-03", 12).unwrap();
        assert_eq!((history.amount, history.months.len()), (None, 2));
        assert!(set_monthly(&conn, "2026-03", Some(m(-1))).is_err());
        assert!(set_monthly(&conn, "2026-3", Some(m(1))).is_err());
        assert!(monthly_history(&conn, "2026-03", 0).is_err());
        assert!(monthly_history(&conn, "2026-03", MAX_HISTORY_MONTHS + 1).is_err());

        // Copy last month fills only what is still empty.
        assert_eq!(copy_last_month(&mut conn, "2026-03").unwrap(), 1);
        assert_eq!(
            month(&conn, "2026-03").unwrap()[0].assigned.minor(),
            500_000
        );
        assert_eq!(copy_last_month(&mut conn, "2026-03").unwrap(), 0);
        assign(&conn, "2026-03", &groceries, 123);
        assert_eq!(copy_last_month(&mut conn, "2026-03").unwrap(), 0);
        assert_eq!(month(&conn, "2026-03").unwrap()[0].assigned.minor(), 123);
    }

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
