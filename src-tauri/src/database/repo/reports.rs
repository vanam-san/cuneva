//! Reports (Phase 7): income vs. expense and cash flow per month, spending by category,
//! spending trends and net worth over time, for a date range, all in the base currency.
//!
//! * Income and expense use the same rows as the register's totals
//!   ([`super::transactions::summary`]): top-level transactions that are not transfers, money in
//!   and money out kept apart. So a report always matches the SQL totals for the same dates.
//! * Spending by category looks at the parts of a split (each has its own category). A refund
//!   in an expense category lowers its spending. Money out with no category counts as
//!   "Uncategorised"; a transfer counts only when it carries a category (to or from an
//!   off-budget account).
//! * Net worth is every account's balance at each month end (the end date for the last month),
//!   assets minus liabilities, as in [`super::balances::totals`].
//!
//! A foreign amount is converted at the rate in effect on its own date; one with no rate is
//! left out and counted (D23).

use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{currencies, decode};
use crate::error::{AppError, AppResult};
use crate::ids::check_date;
use crate::models::AccountType;
use crate::money::Money;
use crate::services::dates::days_in_month;
use crate::services::fx::{Missing, convert_or_count};

/// The longest range a report covers, in months.
pub const MAX_MONTHS: i64 = 240;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportInput {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthFlow {
    /// `YYYY-MM`
    pub month: String,
    pub income: Money,
    /// Money out, as a negative amount.
    pub expense: Money,
    pub net: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryAmount {
    /// `None`: money out with no category.
    pub category_id: Option<String>,
    /// Spent: positive (refunds already taken off).
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub month: String,
    pub category_id: Option<String>,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetWorthPoint {
    pub date: String,
    pub assets: Money,
    pub liabilities: Money,
    pub net: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub currency: String,
    pub decimals: u8,
    pub from: String,
    pub to: String,
    pub income: Money,
    pub expense: Money,
    pub months: Vec<MonthFlow>,
    pub spending: Vec<CategoryAmount>,
    pub trends: Vec<TrendPoint>,
    pub net_worth: Vec<NetWorthPoint>,
    /// Amounts (income, expense and spending rows) with no rate on or before their date.
    pub missing_rates: u32,
    /// Every currency that had no rate somewhere in the report, net worth included.
    pub missing_currencies: Vec<String>,
}

pub(crate) fn month_index(month: &str) -> i64 {
    let y: i64 = month[..4].parse().unwrap_or(0);
    let m: i64 = month[5..7].parse().unwrap_or(1);
    y * 12 + m - 1
}

pub(crate) fn month_text(index: i64) -> String {
    format!(
        "{:04}-{:02}",
        index.div_euclid(12),
        index.rem_euclid(12) + 1
    )
}

pub(crate) fn month_end(index: i64) -> String {
    let (y, m) = (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32);
    format!("{y:04}-{m:02}-{:02}", days_in_month(y, m))
}

pub(crate) fn add(slot: &mut Money, amount: Money) -> AppResult<()> {
    *slot = slot.checked_add(amount)?;
    Ok(())
}

pub fn run(conn: &Connection, input: &ReportInput) -> AppResult<Report> {
    check_date(&input.from, "start date")?;
    check_date(&input.to, "end date")?;
    if input.from > input.to {
        return Err(AppError::Invalid(
            "the start date is after the end date".into(),
        ));
    }
    let first = month_index(&input.from);
    let last = month_index(&input.to);
    if last - first + 1 > MAX_MONTHS {
        return Err(AppError::Invalid(format!(
            "choose at most {} years",
            MAX_MONTHS / 12
        )));
    }
    let book = currencies::rate_book(conn)?;
    let mut missing = Missing::default();
    let mut net_missing = Missing::default();
    let range = params![input.from, input.to];

    // Income and expense per month: the register's totals.
    let mut flows: BTreeMap<i64, (Money, Money)> = (first..=last)
        .map(|i| (i, (Money::ZERO, Money::ZERO)))
        .collect();
    let mut stmt = conn.prepare(
        "SELECT t.date, a.currency,
                coalesce(sum(CASE WHEN t.amount > 0 THEN t.amount END), 0),
                coalesce(sum(CASE WHEN t.amount < 0 THEN t.amount END), 0),
                count(*)
           FROM transactions t JOIN accounts a ON a.id = t.account_id
          WHERE t.parent_id IS NULL AND t.transfer_id IS NULL AND t.date BETWEEN ?1 AND ?2
          GROUP BY t.date, a.currency",
    )?;
    let rows = stmt.query_map(range, |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, u32>(4)?,
        ))
    })?;
    for row in rows {
        let (date, currency, income, expense, n) = row?;
        let income = book.to_base(Money::new(income)?, &currency, &date)?;
        let expense = book.to_base(Money::new(expense)?, &currency, &date)?;
        let (Some(income), Some(expense)) = (income, expense) else {
            missing.add(&currency, n);
            continue;
        };
        let slot = flows.entry(month_index(&date)).or_default();
        add(&mut slot.0, income)?;
        add(&mut slot.1, expense)?;
    }

    // Spending by category and month (split parts, not their parent).
    let mut by_category: BTreeMap<Option<String>, Money> = BTreeMap::new();
    let mut trends: BTreeMap<(i64, Option<String>), Money> = BTreeMap::new();
    let mut ignored = Missing::default();
    let mut stmt = conn.prepare(
        "SELECT t.date, a.currency, t.category_id, sum(t.amount), count(*)
           FROM transactions t
           JOIN accounts a ON a.id = t.account_id
           LEFT JOIN categories c ON c.id = t.category_id
           LEFT JOIN category_groups g ON g.id = c.group_id
          WHERE t.is_parent = 0 AND t.date BETWEEN ?1 AND ?2
            AND (g.kind = 'expense'
                 OR (t.category_id IS NULL AND t.transfer_id IS NULL AND t.amount < 0))
          GROUP BY t.date, a.currency, t.category_id",
    )?;
    let rows = stmt.query_map(range, |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, u32>(4)?,
        ))
    })?;
    for row in rows {
        let (date, currency, category, sum, n) = row?;
        // Counted once already in the income and expense rows above.
        let Some(amount) =
            convert_or_count(&book, &mut ignored, Money::new(sum)?, &currency, &date, n)?
        else {
            continue;
        };
        let spent = amount.neg();
        add(by_category.entry(category.clone()).or_default(), spent)?;
        add(
            trends.entry((month_index(&date), category)).or_default(),
            spent,
        )?;
    }

    // Net worth at each month end.
    struct AccountRow {
        currency: String,
        liability: bool,
        opening: Money,
    }
    let accounts: HashMap<String, AccountRow> = conn
        .prepare("SELECT id, currency, type, opening_balance FROM accounts")?
        .query_map([], |r| {
            let kind: String = r.get(2)?;
            Ok((
                r.get::<_, String>(0)?,
                AccountRow {
                    currency: r.get(1)?,
                    liability: decode(AccountType::parse(&kind), 2, &kind)?.is_liability(),
                    opening: r.get(3)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut balance: HashMap<String, Money> = accounts
        .iter()
        .map(|(id, a)| (id.clone(), a.opening))
        .collect();
    let mut changes: BTreeMap<i64, Vec<(String, Money)>> = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT account_id, substr(date, 1, 7), sum(amount) FROM transactions
          WHERE parent_id IS NULL AND date <= ?1
          GROUP BY account_id, substr(date, 1, 7)",
    )?;
    let rows = stmt.query_map([&input.to], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })?;
    for row in rows {
        let (account, month, sum) = row?;
        let index = month_index(&month);
        if index < first {
            add(balance.entry(account).or_default(), Money::new(sum)?)?;
        } else {
            changes
                .entry(index)
                .or_default()
                .push((account, Money::new(sum)?));
        }
    }
    let mut net_worth = Vec::new();
    for index in first..=last {
        for (account, sum) in changes.get(&index).into_iter().flatten() {
            add(balance.entry(account.clone()).or_default(), *sum)?;
        }
        let date = if index == last {
            input.to.clone()
        } else {
            month_end(index)
        };
        let (mut assets, mut liabilities) = (Money::ZERO, Money::ZERO);
        for (id, amount) in &balance {
            let Some(account) = accounts.get(id) else {
                continue;
            };
            let Some(value) = convert_or_count(
                &book,
                &mut net_missing,
                *amount,
                &account.currency,
                &date,
                1,
            )?
            else {
                continue;
            };
            if account.liability {
                add(&mut liabilities, value)?;
            } else {
                add(&mut assets, value)?;
            }
        }
        net_worth.push(NetWorthPoint {
            date,
            assets,
            liabilities,
            net: assets.checked_add(liabilities)?,
        });
    }

    let months: Vec<MonthFlow> = flows
        .into_iter()
        .map(|(i, (income, expense))| {
            Ok(MonthFlow {
                month: month_text(i),
                income,
                expense,
                net: income.checked_add(expense)?,
            })
        })
        .collect::<AppResult<_>>()?;
    let income = Money::sum(months.iter().map(|m| m.income))?;
    let expense = Money::sum(months.iter().map(|m| m.expense))?;
    let mut spending: Vec<CategoryAmount> = by_category
        .into_iter()
        .map(|(category_id, amount)| CategoryAmount {
            category_id,
            amount,
        })
        .collect();
    spending.sort_by_key(|s| std::cmp::Reverse(s.amount));
    let mut currencies_missing = missing.currencies.clone();
    currencies_missing.extend(net_missing.currencies);
    Ok(Report {
        currency: book.base().to_string(),
        decimals: book.base_decimals(),
        from: input.from.clone(),
        to: input.to.clone(),
        income,
        expense,
        months,
        spending,
        trends: trends
            .into_iter()
            .map(|((i, category_id), amount)| TrendPoint {
                month: month_text(i),
                category_id,
                amount,
            })
            .collect(),
        net_worth,
        missing_rates: missing.count,
        missing_currencies: currencies_missing.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::transactions::tests::{account, category, m, plain, transfer};
    use crate::database::repo::{accounts, balances, transactions};
    use crate::database::test_conn;
    use crate::models::{ExchangeRateInput, SplitInput, TransactionFilter, TransactionInput};
    use crate::money::Rate;

    fn categorised(mut t: TransactionInput, c: &str) -> TransactionInput {
        t.category_id = Some(c.to_string());
        t
    }

    fn report(conn: &Connection, from: &str, to: &str) -> Report {
        run(
            conn,
            &ReportInput {
                from: from.into(),
                to: to.into(),
            },
        )
        .unwrap()
    }

    /// Gate: reports match SQL totals (the register's summary and the balance totals).
    #[test]
    fn reports_match_sql_totals() {
        let mut conn = test_conn();
        let salary = category(&conn, 0);
        let rent = category(&conn, 4);
        let groceries = category(&conn, 9);
        let mut bank_input = accounts::tests::input("Bank", "INR", true);
        bank_input.opening_balance = m(1_000_000);
        let bank = accounts::create(&conn, &bank_input).unwrap().id;
        let cash = account(&conn, "Cash", "INR", true);
        let mut card_input = accounts::tests::input("Card", "INR", true);
        card_input.account_type = AccountType::CreditCard;
        let card = accounts::create(&conn, &card_input).unwrap().id;
        for t in [
            categorised(plain(&bank, "2026-01-01", 5_000_000), &salary),
            categorised(plain(&bank, "2026-01-05", -2_500_000), &rent),
            categorised(plain(&card, "2026-01-09", -120_000), &groceries),
            categorised(plain(&cash, "2026-02-02", 10_000), &groceries), // a refund
            plain(&cash, "2026-02-03", -5_000),                          // no category
            categorised(plain(&bank, "2026-02-01", 5_000_000), &salary),
            categorised(plain(&bank, "2026-03-15", -999), &groceries), // outside the range
        ] {
            transactions::create(&mut conn, &t).unwrap();
        }
        let mut split = plain(&bank, "2026-02-10", -100_000);
        split.splits = vec![
            SplitInput {
                amount: m(-70_000),
                category_id: Some(groceries.clone()),
                payee_id: None,
                notes: String::new(),
            },
            SplitInput {
                amount: m(-30_000),
                category_id: Some(rent.clone()),
                payee_id: None,
                notes: String::new(),
            },
        ];
        transactions::create(&mut conn, &split).unwrap();
        let mut pay_card = transfer(&bank, &card, 120_000);
        pay_card.date = "2026-02-20".into();
        transactions::create_transfer(&mut conn, &pay_card).unwrap();

        let r = report(&conn, "2026-01-01", "2026-02-28");
        let summary = transactions::summary(
            &conn,
            &TransactionFilter {
                from_date: Some("2026-01-01".into()),
                to_date: Some("2026-02-28".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(summary.len(), 1);
        assert_eq!(r.income, summary[0].income);
        assert_eq!(r.expense, summary[0].expense);
        assert_eq!(r.income.minor(), 10_010_000);
        assert_eq!(r.expense.minor(), -2_725_000);
        assert_eq!(
            r.months
                .iter()
                .map(|m| (m.month.as_str(), m.net.minor()))
                .collect::<Vec<_>>(),
            vec![("2026-01", 2_380_000), ("2026-02", 4_905_000)]
        );
        // Spending: rent 25,000 + 300; groceries 1,200 + 700 − 100 refund; 50 uncategorised.
        let spent = |c: Option<&str>| {
            r.spending
                .iter()
                .find(|s| s.category_id.as_deref() == c)
                .map(|s| s.amount.minor())
        };
        assert_eq!(spent(Some(&rent)), Some(2_530_000));
        assert_eq!(spent(Some(&groceries)), Some(180_000));
        assert_eq!(spent(None), Some(5_000));
        assert_eq!(
            r.spending[0].category_id.as_deref(),
            Some(rent.as_str()),
            "largest first"
        );
        // Spending plus the refund equals money out.
        let total: i64 = r.spending.iter().map(|s| s.amount.minor()).sum();
        assert_eq!(total + 10_000, -r.expense.minor());
        // Net worth at the end matches the balance totals on that day.
        let totals = balances::totals(&conn, Some("2026-02-28")).unwrap();
        let last = r.net_worth.last().unwrap();
        assert_eq!(last.date, "2026-02-28");
        assert_eq!(
            (last.assets, last.liabilities, last.net),
            (totals[0].assets, totals[0].liabilities, totals[0].net)
        );
        let jan = balances::totals(&conn, Some("2026-01-31")).unwrap();
        assert_eq!(r.net_worth[0].date, "2026-01-31");
        assert_eq!(r.net_worth[0].net, jan[0].net);
        assert_eq!(r.missing_rates, 0);
    }

    #[test]
    fn foreign_amounts_use_the_rate_of_their_own_date() {
        let mut conn = test_conn();
        let groceries = category(&conn, 9);
        let usd = account(&conn, "USD card", "USD", true);
        let eur = account(&conn, "EUR cash", "EUR", false);
        let set = |conn: &mut Connection, date: &str, rate: &str| {
            currencies::set_rate(
                conn,
                &ExchangeRateInput {
                    from_currency: "USD".into(),
                    to_currency: None,
                    date: date.into(),
                    rate: Rate::parse(rate).unwrap(),
                },
            )
            .unwrap();
        };
        set(&mut conn, "2026-01-01", "83.20");
        set(&mut conn, "2026-02-01", "84.00");
        for t in [
            categorised(plain(&usd, "2026-01-20", -5_000), &groceries), // $50 → ₹4,160.00
            categorised(plain(&usd, "2026-02-20", -5_000), &groceries), // $50 → ₹4,200.00
            plain(&eur, "2026-02-21", -700),                            // no EUR rate
        ] {
            transactions::create(&mut conn, &t).unwrap();
        }
        let r = report(&conn, "2026-01-01", "2026-02-28");
        assert_eq!(r.months[0].expense.minor(), -416_000);
        assert_eq!(
            r.months[1].expense.minor(),
            -420_000,
            "a later rate only changes later dates"
        );
        assert_eq!(r.missing_rates, 1);
        assert_eq!(r.missing_currencies, vec!["EUR"]);
        // Net worth: −$50 at 83.20 on 31 Jan; −$100 at 84.00 on 28 Feb (the EUR wallet unpriced).
        assert_eq!(r.net_worth[0].net.minor(), -416_000);
        assert_eq!(r.net_worth[1].net.minor(), -840_000);
    }

    #[test]
    fn ranges_are_checked() {
        let conn = test_conn();
        assert!(
            run(
                &conn,
                &ReportInput {
                    from: "2026-03-01".into(),
                    to: "2026-02-01".into()
                }
            )
            .is_err()
        );
        assert!(
            run(
                &conn,
                &ReportInput {
                    from: "2000-01-01".into(),
                    to: "2026-02-01".into()
                }
            )
            .is_err()
        );
        assert!(
            run(
                &conn,
                &ReportInput {
                    from: "2026-02-30".into(),
                    to: "2026-03-01".into()
                }
            )
            .is_err()
        );
        let empty = report(&conn, "2024-02-01", "2024-02-29");
        assert_eq!(empty.months.len(), 1);
        assert_eq!(empty.net_worth[0].date, "2024-02-29");
    }
}
