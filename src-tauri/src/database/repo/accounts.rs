//! Accounts: cash, bank, card, loan and asset accounts, each in one currency.

use rusqlite::{Connection, Row, params};

use super::{
    NOW, check_notes, clean_name, count, currencies, decode, expect_changed, in_tx, optional,
    transactions,
};
use crate::error::{AppError, AppResult};
use crate::ids::{check_date, check_id, new_id};
use crate::models::{Account, AccountInput, AccountType};

const COLUMNS: &str = "id, name, type, currency, on_budget, opening_balance, opening_date, \
                       archived, sort_order, notes";

fn account_row(r: &Row<'_>) -> rusqlite::Result<Account> {
    let kind: String = r.get(2)?;
    Ok(Account {
        id: r.get(0)?,
        name: r.get(1)?,
        account_type: decode(AccountType::parse(&kind), 2, &kind)?,
        currency: r.get(3)?,
        on_budget: r.get(4)?,
        opening_balance: r.get(5)?,
        opening_date: r.get(6)?,
        archived: r.get(7)?,
        sort_order: r.get(8)?,
        notes: r.get(9)?,
    })
}

pub fn list(conn: &Connection, include_archived: bool) -> AppResult<Vec<Account>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM accounts
          WHERE ?1 OR archived = 0
          ORDER BY archived, sort_order, name COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map([include_archived], account_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Account> {
    optional(conn.query_row(
        &format!("SELECT {COLUMNS} FROM accounts WHERE id = ?1"),
        [id],
        account_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("account {id}")))
}

fn validate(conn: &Connection, input: &AccountInput) -> AppResult<String> {
    let name = clean_name(&input.name, "account name", 100)?;
    check_date(&input.opening_date, "opening date")?;
    check_notes(&input.notes)?;
    if input.account_type == AccountType::EmergencyFund && input.on_budget {
        return Err(AppError::Invalid(
            "an emergency fund stays out of the budget".into(),
        ));
    }
    let currency = currencies::get(conn, &input.currency)?;
    if !currency.enabled {
        return Err(AppError::Invalid(format!(
            "switch on {} in Settings → Currencies first",
            currency.code
        )));
    }
    Ok(name)
}

pub fn create(conn: &Connection, input: &AccountInput) -> AppResult<Account> {
    let name = validate(conn, input)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO accounts (id, name, type, currency, on_budget, opening_balance,
                               opening_date, sort_order, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            name,
            input.account_type.as_str(),
            input.currency,
            input.on_budget,
            input.opening_balance,
            input.opening_date,
            input.sort_order,
            input.notes
        ],
    )?;
    get(conn, &id)
}

/// Update an account. The currency is fixed once the account has transactions. Moving an
/// account on budget removes categories from its transfers to other on-budget accounts,
/// because such a transfer is not spending.
pub fn update(conn: &mut Connection, id: &str, input: &AccountInput) -> AppResult<Account> {
    check_id(id, "account")?;
    in_tx(conn, |tx| {
        let name = validate(tx, input)?;
        let old = get(tx, id)?;
        if input.on_budget && !old.on_budget {
            transactions::clear_on_budget_transfer_categories(tx, id)?;
        }
        tx.execute(
            &format!(
                "UPDATE accounts SET name = ?2, type = ?3, currency = ?4, on_budget = ?5,
                        opening_balance = ?6, opening_date = ?7, sort_order = ?8, notes = ?9,
                        updated_at = {NOW}
                  WHERE id = ?1"
            ),
            params![
                id,
                name,
                input.account_type.as_str(),
                input.currency,
                input.on_budget,
                input.opening_balance,
                input.opening_date,
                input.sort_order,
                input.notes
            ],
        )?;
        get(tx, id)
    })
}

pub fn set_archived(conn: &Connection, id: &str, archived: bool) -> AppResult<Account> {
    check_id(id, "account")?;
    let changed = conn.execute(
        &format!("UPDATE accounts SET archived = ?2, updated_at = {NOW} WHERE id = ?1"),
        params![id, archived],
    )?;
    expect_changed(changed, "account", id)?;
    get(conn, id)
}

/// Delete an account that has no transactions or schedules; otherwise archive it instead.
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "account")?;
    let n = count(
        conn,
        "SELECT count(*) FROM transactions WHERE account_id = ?1",
        id,
    )?;
    if n > 0 {
        return Err(AppError::Conflict(format!(
            "the account has {n} transaction(s); archive it instead"
        )));
    }
    let s = count(
        conn,
        "SELECT count(*) FROM schedules WHERE account_id = ?1 OR transfer_account_id = ?1",
        id,
    )?;
    if s > 0 {
        return Err(AppError::Conflict(format!(
            "{s} schedule(s) use the account; delete them first"
        )));
    }
    let changed = conn.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
    expect_changed(changed, "account", id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::database::test_conn;
    use crate::money::Money;

    pub(crate) fn input(name: &str, currency: &str, on_budget: bool) -> AccountInput {
        AccountInput {
            name: name.into(),
            account_type: AccountType::Checking,
            currency: currency.into(),
            on_budget,
            opening_balance: Money::ZERO,
            opening_date: "2026-01-01".into(),
            notes: String::new(),
            sort_order: 0,
        }
    }

    #[test]
    fn an_emergency_fund_is_always_off_budget() {
        let mut conn = test_conn();
        let mut fund = input("Runway", "INR", true);
        fund.account_type = AccountType::EmergencyFund;
        assert!(matches!(create(&conn, &fund), Err(AppError::Invalid(_))));
        fund.on_budget = false;
        let acc = create(&conn, &fund).unwrap();
        assert_eq!(acc.account_type, AccountType::EmergencyFund);
        fund.on_budget = true;
        assert!(update(&mut conn, &acc.id, &fund).is_err());
        assert!(
            conn.execute("UPDATE accounts SET on_budget = 1 WHERE id = ?1", [&acc.id])
                .is_err(),
            "the schema refuses it as well"
        );
        // An existing savings account can become the emergency fund.
        let savings = create(&conn, &input("Savings", "INR", true)).unwrap();
        let mut change = input("Savings", "INR", false);
        change.account_type = AccountType::EmergencyFund;
        assert!(!update(&mut conn, &savings.id, &change).unwrap().on_budget);
    }

    #[test]
    fn crud_archive_and_delete() {
        let mut conn = test_conn();
        let mut new = input("HDFC Savings", "INR", true);
        new.account_type = AccountType::Savings;
        new.opening_balance = Money::new(1_250_000).unwrap();
        let acc = create(&conn, &new).unwrap();
        assert_eq!(acc.account_type, AccountType::Savings);
        assert_eq!(acc.opening_balance.minor(), 1_250_000);
        assert!(
            matches!(create(&conn, &new), Err(AppError::Conflict(_))),
            "unique name"
        );

        new.name = "HDFC Savings A/c".into();
        new.notes = "salary account".into();
        let updated = update(&mut conn, &acc.id, &new).unwrap();
        assert_eq!(updated.name, "HDFC Savings A/c");
        assert_eq!(updated.notes, "salary account");

        set_archived(&conn, &acc.id, true).unwrap();
        assert!(list(&conn, false).unwrap().is_empty());
        assert_eq!(list(&conn, true).unwrap().len(), 1);

        delete(&conn, &acc.id).unwrap();
        assert!(matches!(get(&conn, &acc.id), Err(AppError::NotFound(_))));
    }

    #[test]
    fn rejects_bad_input() {
        let conn = test_conn();
        let mut bad = input("Wallet", "USD", true);
        assert!(
            matches!(create(&conn, &bad), Err(AppError::Invalid(_))),
            "USD not enabled"
        );
        bad.currency = "QQQ".into();
        assert!(matches!(create(&conn, &bad), Err(AppError::NotFound(_))));
        bad.currency = "INR".into();
        bad.opening_date = "2026-02-30".into();
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        bad.opening_date = "2026-02-28".into();
        bad.name = " ".into();
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        // The schema itself refuses an unknown type.
        assert!(
            conn.execute(
                "INSERT INTO accounts (id, name, type, currency, opening_date)
                 VALUES (?1, 'x', 'crypto', 'INR', '2026-01-01')",
                [new_id()],
            )
            .is_err()
        );
    }
}
