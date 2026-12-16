//! The ledger: plain transactions, splits and transfers.
//!
//! A split or a transfer is written as a *group*: the group's id is put in `ledger_edits`
//! (open), the rows are written, the group is checked against `ledger_violations` and then
//! removed from `ledger_edits` (close). The database refuses to close an unbalanced group and
//! refuses to change a split or transfer row whose group is not open (see migration 0001).

use rusqlite::types::Value;
use rusqlite::{Connection, Row, params, params_from_iter};

use super::{NOW, check_notes, currencies, decode, in_tx, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_date, check_id, check_opt_id, new_id};
use crate::models::{
    ClearedState, ForeignAmount, Split, Transaction, TransactionFilter, TransactionInput,
    TransferInput,
};
use crate::money::{Money, Rate, convert};

/// Most parts in one split.
pub const MAX_SPLITS: usize = 100;
/// Most tags on one transaction.
pub const MAX_TAGS: usize = 20;
/// Default and largest page size for [`list`].
pub const DEFAULT_LIMIT: u32 = 500;
pub const MAX_LIMIT: u32 = 5000;

// ------------------------------------------------------------------------ ledger groups

/// Write a split or transfer as one checked group. See the module docs.
pub(crate) fn in_group<T>(
    conn: &Connection,
    group_id: &str,
    write: impl FnOnce() -> AppResult<T>,
) -> AppResult<T> {
    conn.execute(
        "INSERT INTO ledger_edits (group_id) VALUES (?1)",
        [group_id],
    )?;
    let out = write()?;
    // Check first for a specific message; the trigger on close is the backstop.
    if let Some(problem) = optional(conn.query_row(
        "SELECT problem FROM ledger_violations WHERE group_id = ?1 LIMIT 1",
        [group_id],
        |r| r.get::<_, String>(0),
    ))? {
        return Err(AppError::Conflict(describe_violation(&problem)));
    }
    conn.execute("DELETE FROM ledger_edits WHERE group_id = ?1", [group_id])?;
    Ok(out)
}

fn describe_violation(problem: &str) -> String {
    match problem {
        "split_sum" => "the parts of the split do not add up to its amount".into(),
        "split_too_few" => "a split needs at least two parts".into(),
        "split_child_mismatch" => "every part of a split must share its account and date".into(),
        "transfer_not_pair" => {
            "a transfer needs exactly two sides in two different accounts".into()
        }
        "transfer_mismatch" => {
            "the two sides of the transfer do not match (amount, direction or date)".into()
        }
        "transfer_category" => {
            "a transfer between two budget accounts cannot have a category".into()
        }
        other => format!("the ledger check failed ({other})"),
    }
}

/// Every unbalanced split or transfer in the file, as `(group_id, problem)`. Empty for a
/// healthy file; used to validate restored backups (Phase 4).
pub fn violations(conn: &Connection) -> AppResult<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT group_id, problem FROM ledger_violations
         UNION ALL SELECT group_id, 'open_edit' FROM ledger_edits
         ORDER BY 1, 2",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Before an account moves on budget: drop categories from its transfers whose other side is
/// already on budget (each transfer is rewritten as a checked group).
pub(crate) fn clear_on_budget_transfer_categories(
    conn: &Connection,
    account_id: &str,
) -> AppResult<()> {
    let ids: Vec<String> = conn
        .prepare(
            "SELECT DISTINCT a.transfer_id
               FROM transactions a
               JOIN transactions b ON b.transfer_id = a.transfer_id AND b.id <> a.id
               JOIN accounts ba ON ba.id = b.account_id
              WHERE a.account_id = ?1 AND ba.on_budget = 1
                AND (a.category_id IS NOT NULL OR b.category_id IS NOT NULL)",
        )?
        .query_map([account_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for transfer_id in ids {
        in_group(conn, &transfer_id, || {
            conn.execute(
                &format!(
                    "UPDATE transactions SET category_id = NULL, updated_at = {NOW}
                      WHERE transfer_id = ?1"
                ),
                [&transfer_id],
            )?;
            Ok(())
        })?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------ reading

const COLUMNS: &str = "t.id, t.account_id, t.date, t.amount, t.payee_id, t.category_id, t.notes, \
    t.cleared, t.transfer_id, \
    (SELECT o.account_id FROM transactions o WHERE o.transfer_id = t.transfer_id AND o.id <> t.id), \
    t.schedule_id, t.import_batch_id, t.original_amount, t.original_currency, t.fx_rate, t.is_parent";

/// A top-level row and whether it is a split parent (its parts are loaded separately).
fn transaction_row(r: &Row<'_>) -> rusqlite::Result<(Transaction, bool)> {
    let cleared: String = r.get(7)?;
    let original_amount: Option<Money> = r.get(12)?;
    let original_currency: Option<String> = r.get(13)?;
    let fx_rate: Option<String> = r.get(14)?;
    let foreign = match (original_amount, original_currency, fx_rate) {
        (Some(amount), Some(currency), Some(rate_text)) => {
            let rate = Rate::parse(&rate_text).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    14,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            Some(ForeignAmount {
                amount,
                currency,
                rate,
            })
        }
        _ => None,
    };
    Ok((
        Transaction {
            id: r.get(0)?,
            account_id: r.get(1)?,
            date: r.get(2)?,
            amount: r.get(3)?,
            payee_id: r.get(4)?,
            category_id: r.get(5)?,
            notes: r.get(6)?,
            cleared: decode(ClearedState::parse(&cleared), 7, &cleared)?,
            transfer_id: r.get(8)?,
            transfer_account_id: r.get(9)?,
            schedule_id: r.get(10)?,
            import_batch_id: r.get(11)?,
            foreign,
            tag_ids: Vec::new(),
            splits: Vec::new(),
        },
        r.get(15)?,
    ))
}

/// Load tags and split parts for rows fetched by `transaction_row`.
fn complete(conn: &Connection, rows: Vec<(Transaction, bool)>) -> AppResult<Vec<Transaction>> {
    let mut tags = conn.prepare_cached(
        "SELECT tag_id FROM transaction_tags WHERE transaction_id = ?1 ORDER BY tag_id",
    )?;
    let mut parts = conn.prepare_cached(
        "SELECT id, amount, category_id, payee_id, notes FROM transactions
          WHERE parent_id = ?1 ORDER BY id",
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for (mut t, is_parent) in rows {
        t.tag_ids = tags
            .query_map([&t.id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        if is_parent {
            t.splits = parts
                .query_map([&t.id], |r| {
                    Ok(Split {
                        id: r.get(0)?,
                        amount: r.get(1)?,
                        category_id: r.get(2)?,
                        payee_id: r.get(3)?,
                        notes: r.get(4)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
        }
        out.push(t);
    }
    Ok(out)
}

/// A top-level transaction (a split part is reached through its parent).
pub fn get(conn: &Connection, id: &str) -> AppResult<Transaction> {
    check_id(id, "transaction")?;
    let row = optional(conn.query_row(
        &format!("SELECT {COLUMNS} FROM transactions t WHERE t.id = ?1 AND t.parent_id IS NULL"),
        [id],
        transaction_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("transaction {id}")))?;
    Ok(complete(conn, vec![row])?.remove(0))
}

/// Top-level transactions matching `filter`, newest first.
pub fn list(conn: &Connection, filter: &TransactionFilter) -> AppResult<Vec<Transaction>> {
    let mut sql = format!(
        "SELECT {COLUMNS} FROM transactions t LEFT JOIN payees p ON p.id = t.payee_id
          WHERE t.parent_id IS NULL"
    );
    let mut args: Vec<Value> = Vec::new();
    if let Some(id) = &filter.account_id {
        check_id(id, "account")?;
        sql.push_str(" AND t.account_id = ?");
        args.push(Value::Text(id.clone()));
    }
    if let Some(id) = &filter.category_id {
        check_id(id, "category")?;
        sql.push_str(
            " AND (t.category_id = ? OR EXISTS (SELECT 1 FROM transactions c
                    WHERE c.parent_id = t.id AND c.category_id = ?))",
        );
        args.push(Value::Text(id.clone()));
        args.push(Value::Text(id.clone()));
    }
    if let Some(id) = &filter.payee_id {
        check_id(id, "payee")?;
        sql.push_str(" AND t.payee_id = ?");
        args.push(Value::Text(id.clone()));
    }
    if let Some(id) = &filter.tag_id {
        check_id(id, "tag")?;
        sql.push_str(
            " AND EXISTS (SELECT 1 FROM transaction_tags tt
                    WHERE tt.transaction_id = t.id AND tt.tag_id = ?)",
        );
        args.push(Value::Text(id.clone()));
    }
    if let Some(date) = &filter.from_date {
        check_date(date, "from date")?;
        sql.push_str(" AND t.date >= ?");
        args.push(Value::Text(date.clone()));
    }
    if let Some(date) = &filter.to_date {
        check_date(date, "to date")?;
        sql.push_str(" AND t.date <= ?");
        args.push(Value::Text(date.clone()));
    }
    if let Some(min) = filter.min_amount {
        sql.push_str(" AND t.amount >= ?");
        args.push(Value::Integer(min.minor()));
    }
    if let Some(max) = filter.max_amount {
        sql.push_str(" AND t.amount <= ?");
        args.push(Value::Integer(max.minor()));
    }
    if let Some(search) = filter
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if search.chars().count() > 200 {
            return Err(AppError::Invalid("search text is too long".into()));
        }
        let pattern = format!("%{}%", escape_like(search));
        sql.push_str(" AND (t.notes LIKE ? ESCAPE '\\' OR p.name LIKE ? ESCAPE '\\')");
        args.push(Value::Text(pattern.clone()));
        args.push(Value::Text(pattern));
    }
    let limit = filter.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    sql.push_str(" ORDER BY t.date DESC, t.id DESC LIMIT ? OFFSET ?");
    args.push(Value::Integer(i64::from(limit)));
    args.push(Value::Integer(i64::from(filter.offset.unwrap_or(0))));

    let rows: Vec<(Transaction, bool)> = conn
        .prepare(&sql)?
        .query_map(params_from_iter(args), transaction_row)?
        .collect::<Result<_, _>>()?;
    complete(conn, rows)
}

fn escape_like(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

// ------------------------------------------------------------------------------ writing

/// What the write path needs to know about an account.
struct AccountBrief {
    currency: String,
    decimals: u8,
    on_budget: bool,
}

fn account_brief(conn: &Connection, id: &str) -> AppResult<AccountBrief> {
    check_id(id, "account")?;
    optional(conn.query_row(
        "SELECT a.currency, c.decimals, a.on_budget
           FROM accounts a JOIN currencies c ON c.code = a.currency
          WHERE a.id = ?1",
        [id],
        |r| {
            Ok(AccountBrief {
                currency: r.get(0)?,
                decimals: r.get(1)?,
                on_budget: r.get(2)?,
            })
        },
    ))?
    .ok_or_else(|| AppError::NotFound(format!("account {id}")))
}

/// Facts about an existing row that decide how it may be changed.
struct RowBrief {
    transfer_id: Option<String>,
    parent_id: Option<String>,
    is_parent: bool,
}

fn row_brief(conn: &Connection, id: &str) -> AppResult<RowBrief> {
    check_id(id, "transaction")?;
    optional(conn.query_row(
        "SELECT transfer_id, parent_id, is_parent FROM transactions WHERE id = ?1",
        [id],
        |r| {
            Ok(RowBrief {
                transfer_id: r.get(0)?,
                parent_id: r.get(1)?,
                is_parent: r.get(2)?,
            })
        },
    ))?
    .ok_or_else(|| AppError::NotFound(format!("transaction {id}")))
}

/// One row to insert or overwrite.
struct RowValues<'a> {
    id: &'a str,
    account_id: &'a str,
    date: &'a str,
    amount: Money,
    payee_id: Option<&'a str>,
    category_id: Option<&'a str>,
    notes: &'a str,
    cleared: ClearedState,
    transfer_id: Option<&'a str>,
    parent_id: Option<&'a str>,
    is_parent: bool,
    schedule_id: Option<&'a str>,
    foreign: Option<&'a ForeignAmount>,
}

fn insert_row(conn: &Connection, v: &RowValues<'_>) -> AppResult<()> {
    conn.execute(
        "INSERT INTO transactions (id, account_id, date, amount, payee_id, category_id, notes,
                                   cleared, transfer_id, parent_id, is_parent, schedule_id,
                                   original_amount, original_currency, fx_rate)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            v.id,
            v.account_id,
            v.date,
            v.amount,
            v.payee_id,
            v.category_id,
            v.notes,
            v.cleared.as_str(),
            v.transfer_id,
            v.parent_id,
            v.is_parent,
            v.schedule_id,
            v.foreign.map(|f| f.amount),
            v.foreign.map(|f| f.currency.as_str()),
            v.foreign.map(|f| f.rate.as_str()),
        ],
    )?;
    Ok(())
}

fn overwrite_row(conn: &Connection, v: &RowValues<'_>) -> AppResult<()> {
    conn.execute(
        &format!(
            "UPDATE transactions SET account_id = ?2, date = ?3, amount = ?4, payee_id = ?5,
                    category_id = ?6, notes = ?7, cleared = ?8, transfer_id = ?9, parent_id = ?10,
                    is_parent = ?11, schedule_id = ?12, original_amount = ?13,
                    original_currency = ?14, fx_rate = ?15, updated_at = {NOW}
              WHERE id = ?1"
        ),
        params![
            v.id,
            v.account_id,
            v.date,
            v.amount,
            v.payee_id,
            v.category_id,
            v.notes,
            v.cleared.as_str(),
            v.transfer_id,
            v.parent_id,
            v.is_parent,
            v.schedule_id,
            v.foreign.map(|f| f.amount),
            v.foreign.map(|f| f.currency.as_str()),
            v.foreign.map(|f| f.rate.as_str()),
        ],
    )?;
    Ok(())
}

fn set_tags(conn: &Connection, transaction_id: &str, tag_ids: &[String]) -> AppResult<()> {
    conn.execute(
        "DELETE FROM transaction_tags WHERE transaction_id = ?1",
        [transaction_id],
    )?;
    let mut insert = conn.prepare_cached(
        "INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2)",
    )?;
    for tag_id in tag_ids {
        insert.execute([transaction_id, tag_id])?;
    }
    Ok(())
}

fn check_tags(tag_ids: &[String]) -> AppResult<()> {
    if tag_ids.len() > MAX_TAGS {
        return Err(AppError::Invalid(format!(
            "a transaction can have at most {MAX_TAGS} tags"
        )));
    }
    tag_ids.iter().try_for_each(|id| check_id(id, "tag"))
}

/// Check a transaction against its account. Returns the account facts.
fn validate(conn: &Connection, input: &TransactionInput) -> AppResult<AccountBrief> {
    let account = account_brief(conn, &input.account_id)?;
    check_date(&input.date, "date")?;
    check_opt_id(input.payee_id.as_deref(), "payee")?;
    check_opt_id(input.category_id.as_deref(), "category")?;
    check_opt_id(input.schedule_id.as_deref(), "schedule")?;
    check_notes(&input.notes)?;
    check_tags(&input.tag_ids)?;

    if let Some(foreign) = &input.foreign {
        let currency = currencies::get(conn, &foreign.currency)?;
        if currency.code == account.currency {
            return Err(AppError::Invalid(
                "a foreign amount must be in a currency other than the account's".into(),
            ));
        }
        let expected = convert(
            foreign.amount,
            currency.decimals,
            account.decimals,
            &foreign.rate,
        )?;
        if expected != input.amount {
            return Err(AppError::Invalid(format!(
                "{} {} at {} is {} {}, not {}",
                foreign.amount.format(currency.decimals),
                currency.code,
                foreign.rate,
                expected.format(account.decimals),
                account.currency,
                input.amount.format(account.decimals),
            )));
        }
    }

    if !input.splits.is_empty() {
        if input.splits.len() < 2 || input.splits.len() > MAX_SPLITS {
            return Err(AppError::Invalid(format!(
                "a split needs 2–{MAX_SPLITS} parts"
            )));
        }
        if input.category_id.is_some() {
            return Err(AppError::Invalid(
                "a split transaction has no category of its own; set it on each part".into(),
            ));
        }
        for part in &input.splits {
            check_opt_id(part.category_id.as_deref(), "category")?;
            check_opt_id(part.payee_id.as_deref(), "payee")?;
            check_notes(&part.notes)?;
        }
        let total = Money::sum(input.splits.iter().map(|s| s.amount))?;
        if total != input.amount {
            return Err(AppError::Invalid(format!(
                "the parts add up to {}, not {}",
                total.format(account.decimals),
                input.amount.format(account.decimals)
            )));
        }
    }
    Ok(account)
}

fn values<'a>(id: &'a str, input: &'a TransactionInput, is_parent: bool) -> RowValues<'a> {
    RowValues {
        id,
        account_id: &input.account_id,
        date: &input.date,
        amount: input.amount,
        payee_id: input.payee_id.as_deref(),
        category_id: input.category_id.as_deref(),
        notes: &input.notes,
        cleared: input.cleared,
        transfer_id: None,
        parent_id: None,
        is_parent,
        schedule_id: input.schedule_id.as_deref(),
        foreign: input.foreign.as_ref(),
    }
}

fn insert_parts(conn: &Connection, parent_id: &str, input: &TransactionInput) -> AppResult<()> {
    for part in &input.splits {
        let id = new_id();
        insert_row(
            conn,
            &RowValues {
                id: &id,
                account_id: &input.account_id,
                date: &input.date,
                amount: part.amount,
                payee_id: part.payee_id.as_deref().or(input.payee_id.as_deref()),
                category_id: part.category_id.as_deref(),
                notes: &part.notes,
                cleared: input.cleared,
                transfer_id: None,
                parent_id: Some(parent_id),
                is_parent: false,
                schedule_id: None,
                foreign: None,
            },
        )?;
    }
    Ok(())
}

/// Create a plain or split transaction.
pub fn create(conn: &mut Connection, input: &TransactionInput) -> AppResult<Transaction> {
    in_tx(conn, |tx| {
        validate(tx, input)?;
        let id = new_id();
        if input.splits.is_empty() {
            insert_row(tx, &values(&id, input, false))?;
        } else {
            in_group(tx, &id, || {
                insert_row(tx, &values(&id, input, true))?;
                insert_parts(tx, &id, input)
            })?;
        }
        set_tags(tx, &id, &input.tag_ids)?;
        get(tx, &id)
    })
}

/// Replace a plain or split transaction. A plain one may become a split and back; the parts
/// of a split are rewritten. Transfers are changed with [`update_transfer`].
pub fn update(conn: &mut Connection, id: &str, input: &TransactionInput) -> AppResult<Transaction> {
    in_tx(conn, |tx| {
        let row = row_brief(tx, id)?;
        if row.transfer_id.is_some() {
            return Err(AppError::Invalid(
                "this is a transfer; edit it as a transfer".into(),
            ));
        }
        if row.parent_id.is_some() {
            return Err(AppError::Invalid(
                "this is part of a split; edit the split instead".into(),
            ));
        }
        validate(tx, input)?;
        let split = !input.splits.is_empty();
        if !split && !row.is_parent {
            overwrite_row(tx, &values(id, input, false))?;
        } else {
            in_group(tx, id, || {
                tx.execute("DELETE FROM transactions WHERE parent_id = ?1", [id])?;
                overwrite_row(tx, &values(id, input, split))?;
                insert_parts(tx, id, input)
            })?;
        }
        set_tags(tx, id, &input.tag_ids)?;
        get(tx, id)
    })
}

/// Delete a transaction. A split goes with its parts and a transfer with both sides.
pub fn delete(conn: &mut Connection, id: &str) -> AppResult<()> {
    in_tx(conn, |tx| {
        let row = row_brief(tx, id)?;
        if row.parent_id.is_some() {
            return Err(AppError::Invalid(
                "this is part of a split; edit or delete the whole split".into(),
            ));
        }
        if let Some(transfer_id) = row.transfer_id {
            in_group(tx, &transfer_id, || {
                tx.execute(
                    "DELETE FROM transactions WHERE transfer_id = ?1",
                    [&transfer_id],
                )?;
                Ok(())
            })
        } else if row.is_parent {
            in_group(tx, id, || {
                tx.execute("DELETE FROM transactions WHERE parent_id = ?1", [id])?;
                tx.execute("DELETE FROM transactions WHERE id = ?1", [id])?;
                Ok(())
            })
        } else {
            tx.execute("DELETE FROM transactions WHERE id = ?1", [id])?;
            Ok(())
        }
    })
}

// ---------------------------------------------------------------------------- transfers

struct TransferPlan<'a> {
    to_amount: Money,
    /// The rate used, kept on the receiving side, when the currencies differ.
    to_foreign: Option<ForeignAmount>,
    from_category: Option<&'a str>,
    to_category: Option<&'a str>,
}

fn plan_transfer<'a>(conn: &Connection, input: &'a TransferInput) -> AppResult<TransferPlan<'a>> {
    if input.from_account_id == input.to_account_id {
        return Err(AppError::Invalid(
            "a transfer needs two different accounts".into(),
        ));
    }
    let from = account_brief(conn, &input.from_account_id)?;
    let to = account_brief(conn, &input.to_account_id)?;
    check_date(&input.date, "date")?;
    check_opt_id(input.payee_id.as_deref(), "payee")?;
    check_opt_id(input.category_id.as_deref(), "category")?;
    check_notes(&input.notes)?;
    check_tags(&input.tag_ids)?;
    if input.amount.minor() <= 0 {
        return Err(AppError::Invalid(
            "the transfer amount must be greater than zero".into(),
        ));
    }

    let (to_amount, to_foreign) = if from.currency == to.currency {
        if input.to_amount.is_some_and(|a| a != input.amount) || input.rate.is_some() {
            return Err(AppError::Invalid(
                "both accounts use the same currency, so the amounts must be equal and need no rate"
                    .into(),
            ));
        }
        (input.amount, None)
    } else {
        let converted = input
            .rate
            .as_ref()
            .map(|rate| convert(input.amount, from.decimals, to.decimals, rate))
            .transpose()?;
        let to_amount = match (input.to_amount, converted) {
            (Some(given), Some(computed)) if given != computed => {
                return Err(AppError::Invalid(format!(
                    "at that rate the other side receives {}, not {}",
                    computed.format(to.decimals),
                    given.format(to.decimals)
                )));
            }
            (Some(given), _) => given,
            (None, Some(computed)) => computed,
            (None, None) => {
                return Err(AppError::Invalid(
                    "a transfer between currencies needs the rate or the amount received".into(),
                ));
            }
        };
        if to_amount.minor() <= 0 {
            return Err(AppError::Invalid(
                "the amount received must be greater than zero".into(),
            ));
        }
        let to_foreign = input.rate.clone().map(|rate| ForeignAmount {
            amount: input.amount,
            currency: from.currency.clone(),
            rate,
        });
        (to_amount, to_foreign)
    };

    let category = input.category_id.as_deref();
    let (from_category, to_category) = match (category, from.on_budget, to.on_budget) {
        (None, _, _) => (None, None),
        (Some(c), true, false) => (Some(c), None),
        (Some(c), false, true) => (None, Some(c)),
        (Some(_), true, true) => {
            return Err(AppError::Invalid(
                "a transfer between two budget accounts has no category".into(),
            ));
        }
        (Some(_), false, false) => {
            return Err(AppError::Invalid(
                "a transfer between two off-budget accounts has no category".into(),
            ));
        }
    };
    Ok(TransferPlan {
        to_amount,
        to_foreign,
        from_category,
        to_category,
    })
}

fn transfer_sides<'a>(
    input: &'a TransferInput,
    plan: &'a TransferPlan<'a>,
    ids: (&'a str, &'a str),
    transfer_id: &'a str,
) -> [RowValues<'a>; 2] {
    let from = RowValues {
        id: ids.0,
        account_id: &input.from_account_id,
        date: &input.date,
        amount: input.amount.neg(),
        payee_id: input.payee_id.as_deref(),
        category_id: plan.from_category,
        notes: &input.notes,
        cleared: input.cleared,
        transfer_id: Some(transfer_id),
        parent_id: None,
        is_parent: false,
        schedule_id: None,
        foreign: None,
    };
    let to = RowValues {
        id: ids.1,
        account_id: &input.to_account_id,
        amount: plan.to_amount,
        category_id: plan.to_category,
        foreign: plan.to_foreign.as_ref(),
        ..from
    };
    [from, to]
}

/// Create a transfer. Returns both sides: `[from, to]`.
pub fn create_transfer(
    conn: &mut Connection,
    input: &TransferInput,
) -> AppResult<[Transaction; 2]> {
    in_tx(conn, |tx| {
        let plan = plan_transfer(tx, input)?;
        let transfer_id = new_id();
        let (from_id, to_id) = (new_id(), new_id());
        in_group(tx, &transfer_id, || {
            for side in transfer_sides(
                input,
                &plan,
                (from_id.as_str(), to_id.as_str()),
                &transfer_id,
            ) {
                insert_row(tx, &side)?;
            }
            Ok(())
        })?;
        set_tags(tx, &from_id, &input.tag_ids)?;
        set_tags(tx, &to_id, &input.tag_ids)?;
        Ok([get(tx, &from_id)?, get(tx, &to_id)?])
    })
}

/// Rewrite both sides of a transfer, keeping their ids. Returns `[from, to]`.
pub fn update_transfer(
    conn: &mut Connection,
    transfer_id: &str,
    input: &TransferInput,
) -> AppResult<[Transaction; 2]> {
    check_id(transfer_id, "transfer")?;
    in_tx(conn, |tx| {
        let plan = plan_transfer(tx, input)?;
        // The sending side is the one with the negative amount.
        let ids: Vec<String> = tx
            .prepare("SELECT id FROM transactions WHERE transfer_id = ?1 ORDER BY amount, id")?
            .query_map([transfer_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let [from_id, to_id] = ids.as_slice() else {
            return Err(AppError::NotFound(format!("transfer {transfer_id}")));
        };
        in_group(tx, transfer_id, || {
            for side in transfer_sides(
                input,
                &plan,
                (from_id.as_str(), to_id.as_str()),
                transfer_id,
            ) {
                overwrite_row(tx, &side)?;
            }
            Ok(())
        })?;
        set_tags(tx, from_id, &input.tag_ids)?;
        set_tags(tx, to_id, &input.tag_ids)?;
        Ok([get(tx, from_id)?, get(tx, to_id)?])
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::database::repo::{accounts, categories, payees, tags};
    use crate::database::test_conn;
    use crate::models::{PayeeInput, SplitInput, TagInput};

    pub(crate) fn m(minor: i64) -> Money {
        Money::new(minor).unwrap()
    }

    pub(crate) fn account(
        conn: &Connection,
        name: &str,
        currency: &str,
        on_budget: bool,
    ) -> String {
        if currency != "INR" {
            currencies::set_enabled(conn, currency, true).unwrap();
        }
        accounts::create(conn, &accounts::tests::input(name, currency, on_budget))
            .unwrap()
            .id
    }

    pub(crate) fn category(conn: &Connection, index: usize) -> String {
        let tree = categories::tree(conn).unwrap();
        tree.iter()
            .flat_map(|g| g.categories.iter())
            .nth(index)
            .unwrap()
            .id
            .clone()
    }

    pub(crate) fn plain(account_id: &str, date: &str, amount: i64) -> TransactionInput {
        TransactionInput {
            account_id: account_id.into(),
            date: date.into(),
            amount: m(amount),
            payee_id: None,
            category_id: None,
            notes: String::new(),
            cleared: ClearedState::Uncleared,
            tag_ids: Vec::new(),
            splits: Vec::new(),
            foreign: None,
            schedule_id: None,
        }
    }

    pub(crate) fn transfer(from: &str, to: &str, amount: i64) -> TransferInput {
        TransferInput {
            from_account_id: from.into(),
            to_account_id: to.into(),
            date: "2026-03-01".into(),
            amount: m(amount),
            to_amount: None,
            rate: None,
            payee_id: None,
            category_id: None,
            notes: String::new(),
            cleared: ClearedState::Uncleared,
            tag_ids: Vec::new(),
        }
    }

    fn part(amount: i64, category_id: Option<String>) -> SplitInput {
        SplitInput {
            amount: m(amount),
            category_id,
            payee_id: None,
            notes: String::new(),
        }
    }

    fn row_count(conn: &Connection) -> i64 {
        conn.query_row("SELECT count(*) FROM transactions", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn plain_crud_with_tags_payee_and_category() {
        let mut conn = test_conn();
        let acc = account(&conn, "Cash", "INR", true);
        let food = category(&conn, 4);
        let payee = payees::create(
            &conn,
            &PayeeInput {
                name: "Chai stall".into(),
                default_category_id: None,
            },
        )
        .unwrap();
        let tag = tags::create(
            &conn,
            &TagInput {
                name: "office".into(),
                color: None,
            },
        )
        .unwrap();

        let mut input = plain(&acc, "2026-03-05", -2_000);
        input.category_id = Some(food.clone());
        input.payee_id = Some(payee.id.clone());
        input.tag_ids = vec![tag.id.clone(), tag.id.clone()];
        input.notes = "two chai".into();
        let t = create(&mut conn, &input).unwrap();
        assert_eq!(t.amount.minor(), -2_000);
        assert_eq!(t.tag_ids, vec![tag.id.clone()], "duplicate tags collapse");
        assert_eq!(t.category_id.as_deref(), Some(food.as_str()));

        input.amount = m(-3_000);
        input.cleared = ClearedState::Cleared;
        input.tag_ids.clear();
        let t2 = update(&mut conn, &t.id, &input).unwrap();
        assert_eq!(t2.amount.minor(), -3_000);
        assert_eq!(t2.cleared, ClearedState::Cleared);
        assert!(t2.tag_ids.is_empty());

        // A category in use cannot be deleted; a payee can (the row keeps its amount).
        assert!(matches!(
            categories::delete(&conn, &food),
            Err(AppError::Conflict(_))
        ));
        payees::delete(&conn, &payee.id).unwrap();
        assert_eq!(get(&conn, &t.id).unwrap().payee_id, None);

        delete(&mut conn, &t.id).unwrap();
        assert!(matches!(get(&conn, &t.id), Err(AppError::NotFound(_))));
        assert!(matches!(
            accounts::delete(&conn, &new_id()),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn rejects_bad_plain_input() {
        let mut conn = test_conn();
        let acc = account(&conn, "Cash", "INR", true);
        let mut bad = plain(&acc, "2026-02-30", -1);
        assert!(matches!(create(&mut conn, &bad), Err(AppError::Invalid(_))));
        bad.date = "2026-02-28".into();
        bad.category_id = Some(new_id());
        assert!(
            matches!(create(&mut conn, &bad), Err(AppError::Conflict(_))),
            "unknown category"
        );
        bad.category_id = None;
        bad.account_id = new_id();
        assert!(matches!(
            create(&mut conn, &bad),
            Err(AppError::NotFound(_))
        ));
        bad.account_id = acc.clone();
        bad.tag_ids = vec![new_id()];
        assert!(
            matches!(create(&mut conn, &bad), Err(AppError::Conflict(_))),
            "unknown tag"
        );
        assert_eq!(row_count(&conn), 0, "nothing half-written");
        assert!(matches!(accounts::delete(&conn, &acc), Ok(())));
    }

    #[test]
    fn account_with_transactions_cannot_be_deleted_or_change_currency() {
        let mut conn = test_conn();
        let acc = account(&conn, "Cash", "INR", true);
        create(&mut conn, &plain(&acc, "2026-03-01", -100)).unwrap();
        assert!(matches!(
            accounts::delete(&conn, &acc),
            Err(AppError::Conflict(_))
        ));
        currencies::set_enabled(&conn, "USD", true).unwrap();
        let mut change = accounts::tests::input("Cash", "USD", true);
        change.opening_date = "2026-01-01".into();
        assert!(matches!(
            accounts::update(&mut conn, &acc, &change),
            Err(AppError::Conflict(_))
        ));
    }

    #[test]
    fn foreign_amount_must_match_the_rate() {
        let mut conn = test_conn();
        currencies::set_enabled(&conn, "USD", true).unwrap();
        let acc = account(&conn, "HDFC", "INR", true);
        let mut input = plain(&acc, "2026-03-01", -416_000);
        input.foreign = Some(ForeignAmount {
            amount: m(-5_000),
            currency: "USD".into(),
            rate: Rate::parse("83.20").unwrap(),
        });
        let t = create(&mut conn, &input).unwrap();
        let foreign = t.foreign.unwrap();
        assert_eq!(foreign.amount.minor(), -5_000);
        assert_eq!(foreign.rate.as_str(), "83.2");

        input.amount = m(-416_001);
        assert!(matches!(
            create(&mut conn, &input),
            Err(AppError::Invalid(_))
        ));
        input.amount = m(-416_000);
        input.foreign.as_mut().unwrap().currency = "INR".into();
        assert!(matches!(
            create(&mut conn, &input),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn split_integrity() {
        let mut conn = test_conn();
        let acc = account(&conn, "Card", "INR", true);
        let (a, b, c) = (category(&conn, 4), category(&conn, 5), category(&conn, 6));
        let mut input = plain(&acc, "2026-03-10", -10_000);
        input.splits = vec![part(-6_000, Some(a.clone())), part(-4_000, Some(b.clone()))];
        let t = create(&mut conn, &input).unwrap();
        assert_eq!(t.splits.len(), 2);
        assert_eq!(t.category_id, None);
        assert_eq!(
            Money::sum(t.splits.iter().map(|s| s.amount)).unwrap(),
            t.amount
        );

        // Parts that do not add up are refused before anything is written.
        let mut bad = input.clone();
        bad.splits[0].amount = m(-5_000);
        assert!(matches!(create(&mut conn, &bad), Err(AppError::Invalid(_))));
        bad.splits = vec![part(-10_000, Some(a.clone()))];
        assert!(
            matches!(create(&mut conn, &bad), Err(AppError::Invalid(_))),
            "one part"
        );
        bad.splits = input.splits.clone();
        bad.category_id = Some(c.clone());
        assert!(
            matches!(create(&mut conn, &bad), Err(AppError::Invalid(_))),
            "parent category"
        );

        // Re-split into three parts, then back to a plain transaction.
        input.amount = m(-12_000);
        input.splits = vec![
            part(-6_000, Some(a.clone())),
            part(-4_000, Some(b.clone())),
            part(-2_000, Some(c.clone())),
        ];
        let t3 = update(&mut conn, &t.id, &input).unwrap();
        assert_eq!(t3.splits.len(), 3);
        assert_eq!(row_count(&conn), 4);
        // A part cannot be edited or deleted on its own.
        let part_id = t3.splits[0].id.clone();
        assert!(matches!(
            delete(&mut conn, &part_id),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            update(&mut conn, &part_id, &plain(&acc, "2026-03-10", -1)),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(get(&conn, &part_id), Err(AppError::NotFound(_))));

        input.splits.clear();
        input.category_id = Some(a.clone());
        let flat = update(&mut conn, &t.id, &input).unwrap();
        assert!(flat.splits.is_empty());
        assert_eq!(row_count(&conn), 1);

        // Split again and delete: the parts go too.
        input.category_id = None;
        input.splits = vec![part(-7_000, None), part(-5_000, None)];
        update(&mut conn, &t.id, &input).unwrap();
        delete(&mut conn, &t.id).unwrap();
        assert_eq!(row_count(&conn), 0);
        assert!(violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn transfer_integrity_same_currency() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let wallet = account(&conn, "Wallet", "INR", true);
        let [from, to] = create_transfer(&mut conn, &transfer(&bank, &wallet, 50_000)).unwrap();
        assert_eq!(from.amount.minor(), -50_000);
        assert_eq!(to.amount.minor(), 50_000);
        assert_eq!(from.transfer_id, to.transfer_id);
        assert_eq!(from.transfer_account_id.as_deref(), Some(wallet.as_str()));
        assert_eq!(to.transfer_account_id.as_deref(), Some(bank.as_str()));

        // Edits keep both sides in step and keep their ids.
        let mut edit = transfer(&bank, &wallet, 70_000);
        edit.cleared = ClearedState::Cleared;
        let tid = from.transfer_id.clone().unwrap();
        let [f2, t2] = update_transfer(&mut conn, &tid, &edit).unwrap();
        assert_eq!(
            (f2.id.as_str(), t2.id.as_str()),
            (from.id.as_str(), to.id.as_str())
        );
        assert_eq!((f2.amount.minor(), t2.amount.minor()), (-70_000, 70_000));

        // A plain update on one side is refused; deleting one side deletes both.
        assert!(matches!(
            update(&mut conn, &from.id, &plain(&bank, "2026-03-01", -1)),
            Err(AppError::Invalid(_))
        ));
        // Bad transfers.
        assert!(matches!(
            create_transfer(&mut conn, &transfer(&bank, &bank, 1)),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            create_transfer(&mut conn, &transfer(&bank, &wallet, 0)),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            create_transfer(&mut conn, &transfer(&bank, &wallet, -5)),
            Err(AppError::Invalid(_))
        ));
        let mut uneven = transfer(&bank, &wallet, 100);
        uneven.to_amount = Some(m(99));
        assert!(matches!(
            create_transfer(&mut conn, &uneven),
            Err(AppError::Invalid(_))
        ));
        let mut categorized = transfer(&bank, &wallet, 100);
        categorized.category_id = Some(category(&conn, 4));
        assert!(matches!(
            create_transfer(&mut conn, &categorized),
            Err(AppError::Invalid(_))
        ));

        delete(&mut conn, &to.id).unwrap();
        assert_eq!(row_count(&conn), 0);
        assert!(violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn transfer_between_currencies() {
        let mut conn = test_conn();
        let usd = account(&conn, "USD wallet", "USD", false);
        let inr = account(&conn, "HDFC", "INR", true);
        let mut input = transfer(&usd, &inr, 5_000); // $50.00
        input.rate = Some(Rate::parse("83.20").unwrap());
        let [from, to] = create_transfer(&mut conn, &input).unwrap();
        assert_eq!(from.amount.minor(), -5_000);
        assert_eq!(to.amount.minor(), 416_000, "₹4,160.00");
        let foreign = to.foreign.unwrap();
        assert_eq!(
            (foreign.amount.minor(), foreign.currency.as_str()),
            (5_000, "USD")
        );

        // Amount received given directly, with no rate.
        let mut direct = transfer(&usd, &inr, 1_000);
        direct.to_amount = Some(m(83_000));
        let [_, received] = create_transfer(&mut conn, &direct).unwrap();
        assert_eq!(received.amount.minor(), 83_000);
        assert!(received.foreign.is_none());

        // Neither, or disagreeing values, are refused.
        assert!(matches!(
            create_transfer(&mut conn, &transfer(&usd, &inr, 100)),
            Err(AppError::Invalid(_))
        ));
        let mut disagree = input.clone();
        disagree.to_amount = Some(m(416_001));
        assert!(matches!(
            create_transfer(&mut conn, &disagree),
            Err(AppError::Invalid(_))
        ));

        // A category goes on the on-budget side (off-budget → on-budget is income).
        let salary = category(&conn, 0);
        let mut income = input.clone();
        income.category_id = Some(salary.clone());
        let [off, on] = create_transfer(&mut conn, &income).unwrap();
        assert_eq!(off.category_id, None);
        assert_eq!(on.category_id.as_deref(), Some(salary.as_str()));

        // Moving the USD wallet on budget clears that category (it is no longer income).
        let mut on_budget = accounts::tests::input("USD wallet", "USD", true);
        on_budget.opening_date = "2026-01-01".into();
        accounts::update(&mut conn, &usd, &on_budget).unwrap();
        assert_eq!(get(&conn, &on.id).unwrap().category_id, None);
        assert!(violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn database_itself_refuses_unbalanced_ledgers() {
        let conn = test_conn();
        let a = account(&conn, "A", "INR", true);
        let b = account(&conn, "B", "INR", true);
        let insert = |id: &str,
                      account: &str,
                      amount: i64,
                      transfer: Option<&str>,
                      parent: Option<&str>,
                      is_parent: bool| {
            conn.execute(
                "INSERT INTO transactions (id, account_id, date, amount, transfer_id, parent_id, is_parent)
                 VALUES (?1, ?2, '2026-03-01', ?3, ?4, ?5, ?6)",
                params![id, account, amount, transfer, parent, is_parent],
            )
        };
        let open = |g: &str| conn.execute("INSERT INTO ledger_edits (group_id) VALUES (?1)", [g]);
        let close = |g: &str| conn.execute("DELETE FROM ledger_edits WHERE group_id = ?1", [g]);

        // Writing a split or transfer row without opening its group is refused.
        let parent = new_id();
        assert!(insert(&parent, &a, -100, None, None, true).is_err());
        let tid = new_id();
        assert!(insert(&new_id(), &a, -100, Some(&tid), None, false).is_err());

        // An unbalanced split cannot be closed.
        open(&parent).unwrap();
        insert(&parent, &a, -100, None, None, true).unwrap();
        insert(&new_id(), &a, -60, None, Some(&parent), false).unwrap();
        insert(&new_id(), &a, -30, None, Some(&parent), false).unwrap();
        let err = AppError::from(close(&parent).unwrap_err());
        assert!(err.to_string().contains("does not balance"), "{err}");
        insert(&new_id(), &a, -10, None, Some(&parent), false).unwrap();
        close(&parent).unwrap();
        // Once closed, its rows are frozen.
        assert!(
            conn.execute(
                "UPDATE transactions SET amount = -1 WHERE parent_id = ?1",
                [&parent]
            )
            .is_err()
        );
        assert!(
            conn.execute("DELETE FROM transactions WHERE parent_id = ?1", [&parent])
                .is_err()
        );

        // A one-sided or uneven transfer cannot be closed.
        open(&tid).unwrap();
        insert(&new_id(), &a, -100, Some(&tid), None, false).unwrap();
        assert!(close(&tid).is_err(), "one side only");
        let other = new_id();
        insert(&other, &b, 90, Some(&tid), None, false).unwrap();
        assert!(close(&tid).is_err(), "uneven amounts");
        conn.execute(
            "UPDATE transactions SET amount = 100 WHERE id = ?1",
            [&other],
        )
        .unwrap();
        conn.execute(
            "UPDATE transactions SET category_id = ?2 WHERE id = ?1",
            params![other, category(&conn, 0)],
        )
        .unwrap();
        assert!(close(&tid).is_err(), "category between on-budget accounts");
        conn.execute(
            "UPDATE transactions SET category_id = NULL WHERE id = ?1",
            [&other],
        )
        .unwrap();
        close(&tid).unwrap();

        // Transfers are never split, and split parents carry no category (CHECK constraints).
        assert!(
            conn.execute(
                "INSERT INTO transactions (id, account_id, date, amount, is_parent, category_id)
             VALUES (?1, ?2, '2026-03-01', 0, 1, ?3)",
                params![new_id(), a, category(&conn, 0)],
            )
            .is_err()
        );
        assert!(violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn list_filters() {
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        let bank = account(&conn, "Bank", "INR", true);
        let food = category(&conn, 4);
        let rent = category(&conn, 5);
        let tag = tags::create(
            &conn,
            &TagInput {
                name: "trip".into(),
                color: None,
            },
        )
        .unwrap();
        let payee = payees::create(
            &conn,
            &PayeeInput {
                name: "Big_Store 100%".into(),
                default_category_id: None,
            },
        )
        .unwrap();

        let mut a = plain(&cash, "2026-01-05", -500);
        a.category_id = Some(food.clone());
        a.notes = "lunch".into();
        a.tag_ids = vec![tag.id.clone()];
        create(&mut conn, &a).unwrap();
        let mut b = plain(&bank, "2026-02-01", -30_000);
        b.payee_id = Some(payee.id.clone());
        b.splits = vec![
            part(-20_000, Some(rent.clone())),
            part(-10_000, Some(food.clone())),
        ];
        create(&mut conn, &b).unwrap();
        create(&mut conn, &plain(&bank, "2026-03-01", 100_000)).unwrap();
        create_transfer(&mut conn, &transfer(&bank, &cash, 2_000)).unwrap();

        let all = list(&conn, &TransactionFilter::default()).unwrap();
        assert_eq!(all.len(), 5, "split parts are not listed on their own");
        assert_eq!(all[0].date, "2026-03-01", "newest first");

        let by = |f: TransactionFilter| list(&conn, &f).unwrap().len();
        assert_eq!(
            by(TransactionFilter {
                account_id: Some(cash.clone()),
                ..Default::default()
            }),
            2
        );
        assert_eq!(
            by(TransactionFilter {
                category_id: Some(food.clone()),
                ..Default::default()
            }),
            2,
            "matches split parts"
        );
        assert_eq!(
            by(TransactionFilter {
                category_id: Some(rent),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                tag_id: Some(tag.id),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                payee_id: Some(payee.id),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                from_date: Some("2026-02-01".into()),
                to_date: Some("2026-02-28".into()),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                min_amount: Some(m(0)),
                ..Default::default()
            }),
            2
        );
        assert_eq!(
            by(TransactionFilter {
                max_amount: Some(m(-10_000)),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                search: Some("LUNCH".into()),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                search: Some("_store 100%".into()),
                ..Default::default()
            }),
            1
        );
        assert_eq!(
            by(TransactionFilter {
                search: Some("%".into()),
                ..Default::default()
            }),
            1,
            "wildcards are literal"
        );
        assert_eq!(
            by(TransactionFilter {
                limit: Some(2),
                offset: Some(4),
                ..Default::default()
            }),
            1
        );
        assert!(
            list(
                &conn,
                &TransactionFilter {
                    from_date: Some("2026-13-01".into()),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
}
