//! Insights for the Visualizations page: the same money as [`super::reports`], cut other ways.
//!
//! * Spending follows the report's rule (split parts; expense categories, refunds taken off;
//!   money out with no category as "Uncategorised"). Income is split parts in income
//!   categories plus money in with no category (that is not a transfer).
//! * Each day's income and spending, spending by category, by payee and by tag, income by
//!   category, and every account's balance at each month end.
//! * An optional list of accounts narrows everything to those accounts.
//!
//! A foreign amount is converted at the rate in effect on its own date; one with no rate is
//! left out and counted (D23). Read only: nothing here writes.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::currencies;
use super::reports::{CategoryAmount, MAX_MONTHS, add, month_end, month_index, month_text};
use crate::error::{AppError, AppResult};
use crate::ids::check_date;
use crate::money::Money;
use crate::services::fx::{Missing, convert_or_count};

/// The most accounts a filter may name.
const MAX_ACCOUNTS: usize = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InsightsInput {
    pub from: String,
    pub to: String,
    /// Only these accounts; `None` or empty for every account.
    #[serde(default)]
    pub account_ids: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayFlow {
    pub date: String,
    pub income: Money,
    /// Spent: positive (refunds already taken off).
    pub spent: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedAmount {
    /// `None`: spending with no payee (never for tags).
    pub id: Option<String>,
    pub name: String,
    pub amount: Money,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSeries {
    pub account_id: String,
    /// The balance at each month end in [`Insights::months`] (the end date for the last one).
    pub balances: Vec<Money>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Insights {
    pub currency: String,
    pub decimals: u8,
    pub from: String,
    pub to: String,
    /// Days with income or spending, oldest first.
    pub days: Vec<DayFlow>,
    /// Spending by category, largest first.
    pub spending: Vec<CategoryAmount>,
    /// Income by category, largest first; `None` is money in with no category.
    pub income: Vec<CategoryAmount>,
    /// Spending by payee, largest first.
    pub payees: Vec<NamedAmount>,
    /// Spending carrying each tag, largest first. A row with two tags counts under both.
    pub tags: Vec<NamedAmount>,
    /// `YYYY-MM`, one per month of the range.
    pub months: Vec<String>,
    pub accounts: Vec<AccountSeries>,
    pub missing_rates: u32,
    pub missing_currencies: Vec<String>,
}

fn sorted(map: BTreeMap<Option<String>, Money>) -> Vec<CategoryAmount> {
    let mut list: Vec<CategoryAmount> = map
        .into_iter()
        .map(|(category_id, amount)| CategoryAmount {
            category_id,
            amount,
        })
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s.amount));
    list
}

fn named(map: HashMap<Option<String>, (String, Money)>) -> Vec<NamedAmount> {
    let mut list: Vec<NamedAmount> = map
        .into_iter()
        .map(|(id, (name, amount))| NamedAmount { id, name, amount })
        .collect();
    list.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.name.cmp(&b.name)));
    list
}

pub fn run(conn: &Connection, input: &InsightsInput) -> AppResult<Insights> {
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
    let only: Option<HashSet<&str>> = match &input.account_ids {
        Some(ids) if ids.len() > MAX_ACCOUNTS => {
            return Err(AppError::Invalid(format!(
                "choose at most {MAX_ACCOUNTS} accounts"
            )));
        }
        Some(ids) if !ids.is_empty() => Some(ids.iter().map(String::as_str).collect()),
        _ => None,
    };
    let wanted = |account: &str| only.as_ref().is_none_or(|set| set.contains(account));
    let book = currencies::rate_book(conn)?;
    let mut missing = Missing::default();
    let mut net_missing = Missing::default();
    let range = params![input.from, input.to];

    // Tags of every row in the range (split parts read their parent's tags too).
    let mut row_tags: HashMap<String, Vec<String>> = HashMap::new();
    let mut tag_names: HashMap<String, String> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT tt.transaction_id, g.id, g.name
           FROM transaction_tags tt
           JOIN tags g ON g.id = tt.tag_id
           JOIN transactions t ON t.id = tt.transaction_id
          WHERE t.date BETWEEN ?1 AND ?2",
    )?;
    let rows = stmt.query_map(range, |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    for row in rows {
        let (transaction, tag, name) = row?;
        row_tags.entry(transaction).or_default().push(tag.clone());
        tag_names.insert(tag, name);
    }

    // Income and spending, one split part or plain row at a time.
    let mut days: BTreeMap<String, (Money, Money)> = BTreeMap::new();
    let mut spending: BTreeMap<Option<String>, Money> = BTreeMap::new();
    let mut income: BTreeMap<Option<String>, Money> = BTreeMap::new();
    let mut payees: HashMap<Option<String>, (String, Money)> = HashMap::new();
    let mut tags: HashMap<Option<String>, (String, Money)> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT t.id, t.parent_id, t.date, t.account_id, a.currency, t.category_id, g.kind,
                coalesce(t.payee_id, p.payee_id), y.name, t.amount
           FROM transactions t
           JOIN accounts a ON a.id = t.account_id
           LEFT JOIN transactions p ON p.id = t.parent_id
           LEFT JOIN payees y ON y.id = coalesce(t.payee_id, p.payee_id)
           LEFT JOIN categories c ON c.id = t.category_id
           LEFT JOIN category_groups g ON g.id = c.group_id
          WHERE t.is_parent = 0 AND t.date BETWEEN ?1 AND ?2
            AND (g.kind IS NOT NULL OR (t.category_id IS NULL AND t.transfer_id IS NULL))",
    )?;
    let rows = stmt.query_map(range, |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, i64>(9)?,
        ))
    })?;
    for row in rows {
        let (id, parent, date, account, currency, category, kind, payee, payee_name, amount) = row?;
        if !wanted(&account) || amount == 0 {
            continue;
        }
        let is_spending = match kind.as_deref() {
            Some("expense") => true,
            Some(_) => false,
            None => amount < 0,
        };
        let Some(value) = convert_or_count(
            &book,
            &mut missing,
            Money::new(amount)?,
            &currency,
            &date,
            1,
        )?
        else {
            continue;
        };
        let day = days.entry(date).or_default();
        if !is_spending {
            add(&mut day.0, value)?;
            add(income.entry(category).or_default(), value)?;
            continue;
        }
        let spent = value.neg();
        add(&mut day.1, spent)?;
        add(spending.entry(category).or_default(), spent)?;
        let slot = payees
            .entry(payee)
            .or_insert_with(|| (payee_name.unwrap_or_default(), Money::ZERO));
        add(&mut slot.1, spent)?;
        let mut seen: Vec<&String> = Vec::new();
        let own = row_tags.get(&id).into_iter().flatten();
        let inherited = parent
            .as_ref()
            .and_then(|p| row_tags.get(p))
            .into_iter()
            .flatten();
        for tag in own.chain(inherited) {
            if seen.contains(&tag) {
                continue;
            }
            seen.push(tag);
            let name = tag_names.get(tag).cloned().unwrap_or_default();
            let slot = tags
                .entry(Some(tag.clone()))
                .or_insert_with(|| (name, Money::ZERO));
            add(&mut slot.1, spent)?;
        }
    }

    // Each account's balance at each month end.
    let mut accounts: Vec<(String, String, Money)> = conn
        .prepare("SELECT id, currency, opening_balance FROM accounts ORDER BY sort_order, name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    accounts.retain(|(id, _, _)| wanted(id));
    let mut balance: HashMap<String, Money> = accounts
        .iter()
        .map(|(id, _, opening)| (id.clone(), *opening))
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
        let Some(slot) = balance.get_mut(&account) else {
            continue;
        };
        let index = month_index(&month);
        if index < first {
            add(slot, Money::new(sum)?)?;
        } else {
            changes
                .entry(index)
                .or_default()
                .push((account, Money::new(sum)?));
        }
    }
    let mut series: Vec<Vec<Money>> = vec![Vec::new(); accounts.len()];
    let mut months = Vec::new();
    for index in first..=last {
        for (account, sum) in changes.get(&index).into_iter().flatten() {
            if let Some(slot) = balance.get_mut(account) {
                add(slot, *sum)?;
            }
        }
        let date = if index == last {
            input.to.clone()
        } else {
            month_end(index)
        };
        for (i, (id, currency, _)) in accounts.iter().enumerate() {
            let amount = balance.get(id).copied().unwrap_or(Money::ZERO);
            let value = convert_or_count(&book, &mut net_missing, amount, currency, &date, 1)?;
            series[i].push(value.unwrap_or(Money::ZERO));
        }
        months.push(month_text(index));
    }

    let mut currencies_missing = missing.currencies.clone();
    currencies_missing.extend(net_missing.currencies);
    Ok(Insights {
        currency: book.base().to_string(),
        decimals: book.base_decimals(),
        from: input.from.clone(),
        to: input.to.clone(),
        days: days
            .into_iter()
            .map(|(date, (income, spent))| DayFlow {
                date,
                income,
                spent,
            })
            .collect(),
        spending: sorted(spending),
        income: sorted(income),
        payees: named(payees),
        tags: named(tags),
        months,
        accounts: accounts
            .into_iter()
            .zip(series)
            .map(|((account_id, _, _), balances)| AccountSeries {
                account_id,
                balances,
            })
            .collect(),
        missing_rates: missing.count,
        missing_currencies: currencies_missing.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::reports::{self, ReportInput};
    use crate::database::repo::transactions::tests::{account, category, m, plain, transfer};
    use crate::database::repo::{balances, payees as payee_repo, tags as tag_repo, transactions};
    use crate::database::test_conn;
    use crate::models::{PayeeInput, SplitInput, TagInput, TransactionInput};

    fn with(mut t: TransactionInput, category: &str) -> TransactionInput {
        t.category_id = Some(category.to_string());
        t
    }

    fn insights(conn: &Connection, from: &str, to: &str, only: Option<Vec<String>>) -> Insights {
        run(
            conn,
            &InsightsInput {
                from: from.into(),
                to: to.into(),
                account_ids: only,
            },
        )
        .unwrap()
    }

    /// The figures add up to the report's: spending by category is the same, every day's
    /// spending sums to it, income plus refunds is the report's money in.
    #[test]
    fn insights_agree_with_the_report() {
        let mut conn = test_conn();
        let salary = category(&conn, 0);
        let rent = category(&conn, 4);
        let groceries = category(&conn, 9);
        let bank = account(&conn, "Bank", "INR", true);
        let cash = account(&conn, "Cash", "INR", true);
        let shop = payee_repo::create(
            &conn,
            &PayeeInput {
                name: "Corner shop".into(),
                default_category_id: None,
            },
        )
        .unwrap()
        .id;
        let home = tag_repo::create(
            &conn,
            &TagInput {
                name: "home".into(),
                color: None,
            },
        )
        .unwrap()
        .id;
        let mut food = with(plain(&cash, "2026-01-09", -120_000), &groceries);
        food.payee_id = Some(shop.clone());
        food.tag_ids = vec![home.clone()];
        let mut refund = with(plain(&cash, "2026-02-02", 10_000), &groceries);
        refund.payee_id = Some(shop.clone());
        for t in [
            with(plain(&bank, "2026-01-01", 5_000_000), &salary),
            with(plain(&bank, "2026-01-05", -2_500_000), &rent),
            food,
            refund,
            plain(&cash, "2026-02-03", -5_000), // no category, no payee
            plain(&bank, "2026-02-04", 7_000),  // money in, no category
            with(plain(&bank, "2026-03-15", -999), &groceries), // outside the range
        ] {
            transactions::create(&mut conn, &t).unwrap();
        }
        let mut split = plain(&bank, "2026-02-10", -100_000);
        split.payee_id = Some(shop.clone());
        split.tag_ids = vec![home.clone()];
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
        let mut move_cash = transfer(&bank, &cash, 50_000);
        move_cash.date = "2026-02-20".into();
        transactions::create_transfer(&mut conn, &move_cash).unwrap();

        let i = insights(&conn, "2026-01-01", "2026-02-28", None);
        let r = reports::run(
            &conn,
            &ReportInput {
                from: "2026-01-01".into(),
                to: "2026-02-28".into(),
            },
        )
        .unwrap();
        assert_eq!(i.spending, r.spending);
        let spent: i64 = i.days.iter().map(|d| d.spent.minor()).sum();
        let by_category: i64 = i.spending.iter().map(|s| s.amount.minor()).sum();
        assert_eq!(spent, by_category);
        // Money in: salary, the uncategorised 70 and the 100 refund (inside spending).
        let earned: i64 = i.income.iter().map(|s| s.amount.minor()).sum();
        assert_eq!(earned + 10_000, r.income.minor());
        assert_eq!(i.income[0].category_id.as_deref(), Some(salary.as_str()));
        assert_eq!(i.income[1].category_id, None);
        // Payees: the shop's 1,200 + 1,000 split − 100 refund, then 25,000 rent with none.
        let none = i.payees.iter().find(|p| p.id.is_none()).unwrap();
        assert_eq!(none.amount.minor(), 2_505_000);
        let corner = i
            .payees
            .iter()
            .find(|p| p.id.as_deref() == Some(&shop))
            .unwrap();
        assert_eq!(
            (corner.name.as_str(), corner.amount.minor()),
            ("Corner shop", 210_000)
        );
        assert_eq!(i.payees[0].id, None, "largest first");
        // The tag: the 1,200 plain row and both parts of the tagged split.
        assert_eq!(i.tags.len(), 1);
        assert_eq!(
            (i.tags[0].name.as_str(), i.tags[0].amount.minor()),
            ("home", 220_000)
        );
        // Balances at each month end match the balance totals.
        assert_eq!(i.months, vec!["2026-01", "2026-02"]);
        let total = |n: usize| -> i64 { i.accounts.iter().map(|a| a.balances[n].minor()).sum() };
        let feb = balances::totals(&conn, Some("2026-02-28")).unwrap();
        assert_eq!(total(1), feb[0].net.minor());
        let jan = balances::totals(&conn, Some("2026-01-31")).unwrap();
        assert_eq!(total(0), jan[0].net.minor());
        assert_eq!(i.missing_rates, 0);
    }

    #[test]
    fn an_account_filter_narrows_everything() {
        let mut conn = test_conn();
        let groceries = category(&conn, 9);
        let bank = account(&conn, "Bank", "INR", true);
        let cash = account(&conn, "Cash", "INR", true);
        for t in [
            with(plain(&bank, "2026-01-05", -40_000), &groceries),
            with(plain(&cash, "2026-01-06", -2_000), &groceries),
        ] {
            transactions::create(&mut conn, &t).unwrap();
        }
        let i = insights(&conn, "2026-01-01", "2026-01-31", Some(vec![cash.clone()]));
        assert_eq!(i.days.len(), 1);
        assert_eq!(i.days[0].spent.minor(), 2_000);
        assert_eq!(i.spending[0].amount.minor(), 2_000);
        assert_eq!(i.accounts.len(), 1);
        assert_eq!(i.accounts[0].account_id, cash);
        assert_eq!(i.accounts[0].balances, vec![m(-2_000)]);
        let all = insights(&conn, "2026-01-01", "2026-01-31", Some(Vec::new()));
        assert_eq!(all.accounts.len(), 2, "an empty list means every account");
    }

    #[test]
    fn ranges_and_filters_are_checked() {
        let conn = test_conn();
        let bad = |from: &str, to: &str, only: Option<Vec<String>>| {
            run(
                &conn,
                &InsightsInput {
                    from: from.into(),
                    to: to.into(),
                    account_ids: only,
                },
            )
            .is_err()
        };
        assert!(bad("2026-03-01", "2026-02-01", None));
        assert!(bad("2000-01-01", "2026-02-01", None));
        assert!(bad("2026-02-30", "2026-03-01", None));
        assert!(bad(
            "2026-01-01",
            "2026-01-31",
            Some(vec![String::new(); 501])
        ));
        let empty = insights(&conn, "2024-02-01", "2024-02-29", None);
        assert!(empty.days.is_empty() && empty.payees.is_empty());
        assert_eq!(empty.months, vec!["2024-02"]);
    }
}
