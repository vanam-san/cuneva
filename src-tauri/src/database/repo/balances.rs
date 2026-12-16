//! Account balances and per-currency totals, computed from the ledger.
//! A split counts once (its parent row); its parts only carry categories.

use std::collections::BTreeMap;

use rusqlite::Connection;

use super::decode;
use crate::error::AppResult;
use crate::ids::check_date;
use crate::models::{AccountBalance, AccountType, CurrencyTotal};
use crate::money::Money;

struct Row {
    balance: AccountBalance,
    account_type: AccountType,
}

fn rows(conn: &Connection, as_of: Option<&str>) -> AppResult<Vec<Row>> {
    if let Some(date) = as_of {
        check_date(date, "balance date")?;
    }
    let mut stmt = conn.prepare(
        "SELECT a.id, a.currency, a.type, a.opening_balance,
                coalesce(sum(t.amount), 0),
                coalesce(sum(CASE WHEN t.cleared <> 'uncleared' THEN t.amount END), 0),
                count(t.id)
           FROM accounts a
           LEFT JOIN transactions t
                  ON t.account_id = a.id AND t.parent_id IS NULL AND (?1 IS NULL OR t.date <= ?1)
          GROUP BY a.id
          ORDER BY a.archived, a.sort_order, a.name COLLATE NOCASE",
    )?;
    let raw = stmt
        .query_map([as_of], |r| {
            let kind: String = r.get(2)?;
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                decode(AccountType::parse(&kind), 2, &kind)?,
                r.get::<_, Money>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    raw.into_iter()
        .map(
            |(account_id, currency, account_type, opening, total, cleared, n)| {
                Ok(Row {
                    balance: AccountBalance {
                        account_id,
                        currency,
                        balance: opening.checked_add(Money::new(total)?)?,
                        cleared_balance: opening.checked_add(Money::new(cleared)?)?,
                        transaction_count: n,
                    },
                    account_type,
                })
            },
        )
        .collect()
}

/// The balance of every account (archived ones included), optionally as of a date.
pub fn accounts(conn: &Connection, as_of: Option<&str>) -> AppResult<Vec<AccountBalance>> {
    Ok(rows(conn, as_of)?.into_iter().map(|r| r.balance).collect())
}

/// Assets, liabilities and net worth per currency, each in its own currency.
pub fn totals(conn: &Connection, as_of: Option<&str>) -> AppResult<Vec<CurrencyTotal>> {
    let mut by_currency: BTreeMap<String, (Money, Money)> = BTreeMap::new();
    for row in rows(conn, as_of)? {
        let entry = by_currency
            .entry(row.balance.currency)
            .or_insert((Money::ZERO, Money::ZERO));
        if row.account_type.is_liability() {
            entry.1 = entry.1.checked_add(row.balance.balance)?;
        } else {
            entry.0 = entry.0.checked_add(row.balance.balance)?;
        }
    }
    by_currency
        .into_iter()
        .map(|(currency, (assets, liabilities))| {
            Ok(CurrencyTotal {
                currency,
                assets,
                liabilities,
                net: assets.checked_add(liabilities)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::transactions::tests::{account, m, plain, transfer};
    use crate::database::repo::{accounts as account_repo, currencies, transactions};
    use crate::database::test_conn;
    use crate::models::{ClearedState, SplitInput};
    use crate::money::Rate;

    #[test]
    fn balances_match_hand_computed_fixture() {
        let mut conn = test_conn();
        // Bank: opening ₹10,000.00
        let mut bank_input = account_repo::tests::input("Bank", "INR", true);
        bank_input.opening_balance = m(1_000_000);
        let bank = account_repo::create(&conn, &bank_input).unwrap().id;
        let cash = account(&conn, "Cash", "INR", true);
        let mut card_input = account_repo::tests::input("Card", "INR", true);
        card_input.account_type = AccountType::CreditCard;
        let card = account_repo::create(&conn, &card_input).unwrap().id;
        let usd = account(&conn, "USD wallet", "USD", false);

        // Bank: +₹50,000 salary (cleared) − ₹2,000 to cash = ₹58,000; cleared ₹60,000.
        let mut salary = plain(&bank, "2026-03-01", 5_000_000);
        salary.cleared = ClearedState::Cleared;
        transactions::create(&mut conn, &salary).unwrap();
        transactions::create_transfer(&mut conn, &transfer(&bank, &cash, 200_000)).unwrap();
        // Cash: +₹2,000 − ₹750 split (₹500 + ₹250) = ₹1,250.
        let mut split = plain(&cash, "2026-03-02", -75_000);
        split.splits = vec![
            SplitInput {
                amount: m(-50_000),
                category_id: None,
                payee_id: None,
                notes: String::new(),
            },
            SplitInput {
                amount: m(-25_000),
                category_id: None,
                payee_id: None,
                notes: String::new(),
            },
        ];
        transactions::create(&mut conn, &split).unwrap();
        // Card: −₹3,000 (a liability).
        transactions::create(&mut conn, &plain(&card, "2026-03-03", -300_000)).unwrap();
        // USD wallet: +$100.00 on 2026-04-01.
        transactions::create(&mut conn, &plain(&usd, "2026-04-01", 10_000)).unwrap();

        let by_id = |id: &str, as_of| {
            accounts(&conn, as_of)
                .unwrap()
                .into_iter()
                .find(|b| b.account_id == id)
                .unwrap()
        };
        let b = by_id(&bank, None);
        assert_eq!(
            (
                b.balance.minor(),
                b.cleared_balance.minor(),
                b.transaction_count
            ),
            (5_800_000, 6_000_000, 2)
        );
        let c = by_id(&cash, None);
        assert_eq!(
            (c.balance.minor(), c.transaction_count),
            (125_000, 2),
            "a split counts once"
        );
        assert_eq!(by_id(&card, None).balance.minor(), -300_000);
        assert_eq!(by_id(&usd, None).balance.minor(), 10_000);
        assert_eq!(
            by_id(&usd, Some("2026-03-31")).balance.minor(),
            0,
            "as of a date"
        );

        let totals = totals(&conn, None).unwrap();
        let inr = totals.iter().find(|t| t.currency == "INR").unwrap();
        // Assets: 58,000 + 1,250 = ₹59,250; liabilities −₹3,000; net ₹56,250.
        assert_eq!(
            (inr.assets.minor(), inr.liabilities.minor(), inr.net.minor()),
            (5_925_000, -300_000, 5_625_000)
        );
        let usd_total = totals.iter().find(|t| t.currency == "USD").unwrap();
        assert_eq!(usd_total.net.minor(), 10_000);
        assert!(accounts(&conn, Some("2026-02-30")).is_err());
    }

    #[test]
    fn transfer_between_currencies_balances_both_sides() {
        let mut conn = test_conn();
        currencies::set_enabled(&conn, "USD", true).unwrap();
        let usd = account(&conn, "USD wallet", "USD", false);
        let inr = account(&conn, "HDFC", "INR", true);
        let mut input = transfer(&usd, &inr, 5_000);
        input.rate = Some(Rate::parse("83.20").unwrap());
        transactions::create_transfer(&mut conn, &input).unwrap();
        let all = accounts(&conn, None).unwrap();
        let get = |id: &str| {
            all.iter()
                .find(|b| b.account_id == id)
                .unwrap()
                .balance
                .minor()
        };
        assert_eq!(get(&usd), -5_000, "$50.00 out");
        assert_eq!(get(&inr), 416_000, "₹4,160.00 in");
    }
}
