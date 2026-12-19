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
    BulkResult, BulkUpdate, ClearedState, ForeignAmount, PageCursor, ReconcileInput,
    ReconcileResult, Split, Transaction, TransactionFilter, TransactionInput, TransactionSummary,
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

/// Like [`in_group`] for several groups at once (bulk edits, reconcile, payee merge): every
/// group is opened, `write` runs, then each is checked and closed.
pub(crate) fn in_groups<T>(
    conn: &Connection,
    group_ids: &[String],
    write: impl FnOnce() -> AppResult<T>,
) -> AppResult<T> {
    let mut open =
        conn.prepare_cached("INSERT OR IGNORE INTO ledger_edits (group_id) VALUES (?1)")?;
    for id in group_ids {
        open.execute([id])?;
    }
    let out = write()?;
    let mut check =
        conn.prepare_cached("SELECT problem FROM ledger_violations WHERE group_id = ?1 LIMIT 1")?;
    let mut close = conn.prepare_cached("DELETE FROM ledger_edits WHERE group_id = ?1")?;
    for id in group_ids {
        if let Some(problem) = optional(check.query_row([id], |r| r.get::<_, String>(0)))? {
            return Err(AppError::Conflict(describe_violation(&problem)));
        }
        close.execute([id])?;
    }
    Ok(out)
}

/// The ledger group a stored row belongs to (its transfer, its split, or itself as a split
/// parent), or `None` for a plain row. SQL expression over alias `t`.
pub(crate) const GROUP_OF: &str =
    "coalesce(t.transfer_id, t.parent_id, CASE WHEN t.is_parent = 1 THEN t.id END)";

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
        "transfer_fx" => {
            "the two sides of a transfer between currencies do not match (the amount sent or its currency)"
                .into()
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

/// The `FROM … WHERE …` part shared by [`list`], [`summary`] and export: top-level rows
/// (`t`, with payee `p`) matching `filter`. Paging (limit, offset, cursor) is not applied.
pub(crate) fn filter_sql(filter: &TransactionFilter) -> AppResult<(String, Vec<Value>)> {
    let mut sql = String::from(
        " FROM transactions t LEFT JOIN payees p ON p.id = t.payee_id WHERE t.parent_id IS NULL",
    );
    let mut args: Vec<Value> = Vec::new();
    if let Some(state) = filter.cleared {
        sql.push_str(" AND t.cleared = ?");
        args.push(Value::Text(state.as_str().into()));
    }
    if let Some(id) = &filter.import_batch_id {
        check_id(id, "import")?;
        sql.push_str(" AND t.import_batch_id = ?");
        args.push(Value::Text(id.clone()));
    }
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
    Ok((sql, args))
}

/// Top-level transactions matching `filter`, newest first. Page with `before` (keyset, fast
/// at any depth) or `offset`.
pub fn list(conn: &Connection, filter: &TransactionFilter) -> AppResult<Vec<Transaction>> {
    let (sql, args) = list_sql(filter)?;
    let rows: Vec<(Transaction, bool)> = conn
        .prepare(&sql)?
        .query_map(params_from_iter(args), transaction_row)?
        .collect::<Result<_, _>>()?;
    complete(conn, rows)
}

/// The SQL and arguments of one `list` page.
fn list_sql(filter: &TransactionFilter) -> AppResult<(String, Vec<Value>)> {
    let (from, mut args) = filter_sql(filter)?;
    let mut sql = format!("SELECT {COLUMNS}{from}");
    if let Some(cursor) = &filter.before {
        check_date(&cursor.date, "page date")?;
        check_id(&cursor.id, "page")?;
        sql.push_str(" AND (t.date < ? OR (t.date = ? AND t.id < ?))");
        args.push(Value::Text(cursor.date.clone()));
        args.push(Value::Text(cursor.date.clone()));
        args.push(Value::Text(cursor.id.clone()));
    }
    let limit = filter.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    sql.push_str(" ORDER BY t.date DESC, t.id DESC LIMIT ? OFFSET ?");
    args.push(Value::Integer(i64::from(limit)));
    args.push(Value::Integer(i64::from(filter.offset.unwrap_or(0))));
    Ok((sql, args))
}

/// Every top-level transaction matching `filter` (its paging ignored), newest first, read in
/// pages so memory use stays bounded per query. Used by export.
pub fn list_all(conn: &Connection, filter: &TransactionFilter) -> AppResult<Vec<Transaction>> {
    let mut page = TransactionFilter {
        limit: Some(MAX_LIMIT),
        offset: None,
        before: None,
        ..filter.clone()
    };
    let mut out = Vec::new();
    loop {
        let rows = list(conn, &page)?;
        let done = rows.len() < MAX_LIMIT as usize;
        if let Some(last) = rows.last() {
            page.before = Some(PageCursor {
                date: last.date.clone(),
                id: last.id.clone(),
            });
        }
        out.extend(rows);
        if done {
            return Ok(out);
        }
    }
}

/// Count and totals per currency for the rows matching `filter` (paging ignored).
pub fn summary(
    conn: &Connection,
    filter: &TransactionFilter,
) -> AppResult<Vec<TransactionSummary>> {
    let (from, args) = filter_sql(filter)?;
    let sql = format!(
        "SELECT a.currency, count(*),
                coalesce(sum(CASE WHEN t.transfer_id IS NULL AND t.amount > 0 THEN t.amount END), 0),
                coalesce(sum(CASE WHEN t.transfer_id IS NULL AND t.amount < 0 THEN t.amount END), 0),
                coalesce(sum(CASE WHEN t.transfer_id IS NOT NULL THEN t.amount END), 0)
           {from_rest}
          GROUP BY a.currency ORDER BY a.currency",
        from_rest = from.replacen(
            " FROM transactions t",
            " FROM transactions t JOIN accounts a ON a.id = t.account_id",
            1
        )
    );
    let raw: Vec<(String, i64, i64, i64, i64)> = conn
        .prepare(&sql)?
        .query_map(params_from_iter(args), |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    raw.into_iter()
        .map(|(currency, count, income, expense, transfers)| {
            Ok(TransactionSummary {
                currency,
                count,
                income: Money::new(income)?,
                expense: Money::new(expense)?,
                transfers: Money::new(transfers)?,
            })
        })
        .collect()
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
    in_tx(conn, |tx| create_in(tx, input))
}

/// [`create`] inside a transaction the caller holds.
pub(crate) fn create_in(tx: &Connection, input: &TransactionInput) -> AppResult<Transaction> {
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
    in_tx(conn, |tx| delete_one(tx, id))
}

/// [`delete`] inside a caller's transaction.
pub(crate) fn delete_one(conn: &Connection, id: &str) -> AppResult<()> {
    let row = row_brief(conn, id)?;
    if row.parent_id.is_some() {
        return Err(AppError::Invalid(
            "this is part of a split; edit or delete the whole split".into(),
        ));
    }
    if let Some(transfer_id) = row.transfer_id {
        in_group(conn, &transfer_id, || {
            conn.execute(
                "DELETE FROM transactions WHERE transfer_id = ?1",
                [&transfer_id],
            )?;
            Ok(())
        })
    } else if row.is_parent {
        in_group(conn, id, || {
            conn.execute("DELETE FROM transactions WHERE parent_id = ?1", [id])?;
            conn.execute("DELETE FROM transactions WHERE id = ?1", [id])?;
            Ok(())
        })
    } else {
        conn.execute("DELETE FROM transactions WHERE id = ?1", [id])?;
        Ok(())
    }
}

// ------------------------------------------------------------------------- bulk changes

/// Most transactions in one bulk change.
pub const MAX_BULK: usize = 5000;

fn check_bulk_ids(ids: &[String]) -> AppResult<()> {
    if ids.is_empty() || ids.len() > MAX_BULK {
        return Err(AppError::Invalid(format!(
            "select 1–{MAX_BULK} transactions"
        )));
    }
    ids.iter().try_for_each(|id| check_id(id, "transaction"))
}

/// Delete several transactions in one go (all or nothing). Choosing both sides of a transfer
/// is fine: the second is counted as skipped. Parts of a split are skipped; delete the split.
pub fn bulk_delete(conn: &mut Connection, ids: &[String]) -> AppResult<BulkResult> {
    check_bulk_ids(ids)?;
    in_tx(conn, |tx| {
        let mut result = BulkResult::default();
        for id in ids {
            match row_brief(tx, id) {
                Ok(row) if row.parent_id.is_none() => {
                    delete_one(tx, id)?;
                    result.changed += 1;
                }
                Ok(_) | Err(AppError::NotFound(_)) => result.skipped += 1,
                Err(e) => return Err(e),
            }
        }
        super::meta::audit(
            tx,
            "bulk_delete",
            &format!("{} deleted, {} skipped", result.changed, result.skipped),
        )?;
        Ok(result)
    })
}

/// Apply one change to several top-level transactions (all or nothing).
///
/// * Category: plain transactions only. Transfers and splits keep theirs and count as skipped.
/// * Payee and cleared state: any row; a split's parts follow its cleared state.
/// * Tags: any row.
pub fn bulk_update(conn: &mut Connection, change: &BulkUpdate) -> AppResult<BulkResult> {
    check_bulk_ids(&change.ids)?;
    check_opt_id(change.category_id.as_deref(), "category")?;
    check_opt_id(change.payee_id.as_deref(), "payee")?;
    check_tags(&change.add_tag_ids)?;
    check_tags(&change.remove_tag_ids)?;
    if change.category_id.is_some() && change.clear_category {
        return Err(AppError::Invalid(
            "either set a category or remove it, not both".into(),
        ));
    }
    if change.payee_id.is_some() && change.clear_payee {
        return Err(AppError::Invalid(
            "either set a payee or remove it, not both".into(),
        ));
    }
    let category = change.category_id.is_some() || change.clear_category;
    let payee = change.payee_id.is_some() || change.clear_payee;
    let anything = category
        || payee
        || change.cleared.is_some()
        || !change.add_tag_ids.is_empty()
        || !change.remove_tag_ids.is_empty();
    if !anything {
        return Err(AppError::Invalid("choose what to change".into()));
    }

    in_tx(conn, |tx| {
        let mut result = BulkResult::default();
        let mut rows: Vec<(String, RowBrief)> = Vec::with_capacity(change.ids.len());
        for id in &change.ids {
            match row_brief(tx, id) {
                Ok(row) if row.parent_id.is_none() => rows.push((id.clone(), row)),
                Ok(_) | Err(AppError::NotFound(_)) => result.skipped += 1,
                Err(e) => return Err(e),
            }
        }
        let groups: Vec<String> = rows
            .iter()
            .filter_map(|(id, r)| {
                r.transfer_id
                    .clone()
                    .or_else(|| r.is_parent.then(|| id.clone()))
            })
            .collect();
        in_groups(tx, &groups, || {
            let mut set_category = tx.prepare_cached(&format!(
                "UPDATE transactions SET category_id = ?2, updated_at = {NOW} WHERE id = ?1"
            ))?;
            let mut set_payee = tx.prepare_cached(&format!(
                "UPDATE transactions SET payee_id = ?2, updated_at = {NOW} WHERE id = ?1"
            ))?;
            let mut set_cleared = tx.prepare_cached(&format!(
                "UPDATE transactions SET cleared = ?2, updated_at = {NOW}
                  WHERE id = ?1 OR parent_id = ?1"
            ))?;
            let mut add_tag = tx.prepare_cached(
                "INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2)",
            )?;
            let mut remove_tag = tx.prepare_cached(
                "DELETE FROM transaction_tags WHERE transaction_id = ?1 AND tag_id = ?2",
            )?;
            for (id, row) in &rows {
                let plain = row.transfer_id.is_none() && !row.is_parent;
                let mut skipped = false;
                if category {
                    if plain {
                        set_category.execute(params![id, change.category_id])?;
                    } else {
                        skipped = true;
                    }
                }
                if payee {
                    set_payee.execute(params![id, change.payee_id])?;
                }
                if let Some(state) = change.cleared {
                    set_cleared.execute(params![id, state.as_str()])?;
                }
                for tag in &change.add_tag_ids {
                    add_tag.execute([id, tag])?;
                }
                for tag in &change.remove_tag_ids {
                    remove_tag.execute([id, tag])?;
                }
                if skipped {
                    result.skipped += 1;
                } else {
                    result.changed += 1;
                }
            }
            Ok(())
        })?;
        super::meta::audit(
            tx,
            "bulk_edit",
            &format!("{} changed, {} skipped", result.changed, result.skipped),
        )?;
        Ok(result)
    })
}

/// Reconcile an account against a bank statement. See [`ReconcileInput`].
pub fn reconcile(conn: &mut Connection, input: &ReconcileInput) -> AppResult<ReconcileResult> {
    let account = account_brief(conn, &input.account_id)?;
    check_date(&input.statement_date, "statement date")?;
    in_tx(conn, |tx| {
        let (opening, cleared): (Money, i64) = tx.query_row(
            "SELECT a.opening_balance,
                    coalesce((SELECT sum(t.amount) FROM transactions t
                               WHERE t.account_id = a.id AND t.parent_id IS NULL
                                 AND t.cleared <> 'uncleared' AND t.date <= ?2), 0)
               FROM accounts a WHERE a.id = ?1",
            params![input.account_id, input.statement_date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let cleared_balance = opening.checked_add(Money::new(cleared)?)?;
        if cleared_balance != input.statement_balance {
            let difference = input.statement_balance.checked_sub(cleared_balance)?;
            return Err(AppError::Conflict(format!(
                "the cleared balance is {} but the statement says {} (difference {}); \
                 mark the missing transactions as cleared first",
                cleared_balance.format(account.decimals),
                input.statement_balance.format(account.decimals),
                difference.format(account.decimals),
            )));
        }
        let groups: Vec<String> = tx
            .prepare(&format!(
                "SELECT DISTINCT {GROUP_OF} FROM transactions t
                  WHERE t.account_id = ?1 AND t.cleared = 'cleared' AND t.date <= ?2
                    AND {GROUP_OF} IS NOT NULL"
            ))?
            .query_map(params![input.account_id, input.statement_date], |r| {
                r.get(0)
            })?
            .collect::<Result<_, _>>()?;
        let reconciled = in_groups(tx, &groups, || {
            let top = tx.query_row(
                "SELECT count(*) FROM transactions
                  WHERE account_id = ?1 AND cleared = 'cleared' AND date <= ?2
                    AND parent_id IS NULL",
                params![input.account_id, input.statement_date],
                |r| r.get::<_, u32>(0),
            )?;
            tx.execute(
                &format!(
                    "UPDATE transactions SET cleared = 'reconciled', updated_at = {NOW}
                      WHERE account_id = ?1 AND cleared = 'cleared' AND date <= ?2"
                ),
                params![input.account_id, input.statement_date],
            )?;
            Ok(top)
        })?;
        super::meta::audit(
            tx,
            "reconcile",
            &format!(
                "account {}: {reconciled} reconciled up to {}",
                input.account_id, input.statement_date
            ),
        )?;
        Ok(ReconcileResult {
            reconciled,
            cleared_balance,
        })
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
        schedule_id: input.schedule_id.as_deref(),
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
    in_tx(conn, |tx| create_transfer_in(tx, input))
}

/// [`create_transfer`] inside a transaction the caller holds.
pub(crate) fn create_transfer_in(
    tx: &Connection,
    input: &TransferInput,
) -> AppResult<[Transaction; 2]> {
    check_opt_id(input.schedule_id.as_deref(), "schedule")?;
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
            schedule_id: None,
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

    /// D25 (schema 3): a transfer between currencies balances on both sides in SQL too.
    #[test]
    fn database_refuses_mismatched_transfers_between_currencies() {
        let mut conn = test_conn();
        let usd = account(&conn, "USD wallet", "USD", true);
        let inr = account(&conn, "Bank", "INR", true);
        let inr2 = account(&conn, "Cash", "INR", true);
        let mut input = transfer(&usd, &inr, 5_000);
        input.rate = Some(Rate::parse("83.20").unwrap());
        let [from, to] = create_transfer(&mut conn, &input).unwrap();
        let tid = from.transfer_id.clone().unwrap();
        assert!(violations(&conn).unwrap().is_empty());

        let open =
            |c: &Connection| c.execute("INSERT INTO ledger_edits (group_id) VALUES (?1)", [&tid]);
        let close =
            |c: &Connection| c.execute("DELETE FROM ledger_edits WHERE group_id = ?1", [&tid]);
        let tamper = |c: &Connection, sql: &str| {
            open(c).unwrap();
            c.execute(sql, [&to.id]).unwrap();
            // The caller rolls the transaction back, open group and all.
            close(c).is_err()
        };
        let tx = conn.transaction().unwrap();
        assert!(
            tamper(
                &tx,
                "UPDATE transactions SET original_amount = 4999 WHERE id = ?1"
            ),
            "the amount sent no longer matches"
        );
        tx.rollback().unwrap();
        let tx = conn.transaction().unwrap();
        assert!(
            tamper(
                &tx,
                "UPDATE transactions SET original_currency = 'EUR' WHERE id = ?1"
            ),
            "the wrong currency"
        );
        tx.rollback().unwrap();
        // The other side is still free to be read as balanced.
        assert!(violations(&conn).unwrap().is_empty());

        // Foreign fields on a transfer between two INR accounts are refused.
        let [same_from, same_to] = create_transfer(&mut conn, &transfer(&inr, &inr2, 100)).unwrap();
        let sid = same_from.transfer_id.unwrap();
        conn.execute("INSERT INTO ledger_edits (group_id) VALUES (?1)", [&sid])
            .unwrap();
        conn.execute(
            "UPDATE transactions SET original_amount = -100, original_currency = 'INR', fx_rate = '1'
              WHERE id = ?1",
            [&same_to.id],
        )
        .unwrap();
        let err = conn
            .execute("DELETE FROM ledger_edits WHERE group_id = ?1", [&sid])
            .unwrap_err();
        assert!(AppError::from(err).to_string().contains("does not balance"));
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

    // ------------------------------------------------------------- Phase 5: paging, bulk

    #[test]
    fn keyset_paging_walks_every_row_once() {
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        for day in 1..=9 {
            for _ in 0..3 {
                create(&mut conn, &plain(&cash, &format!("2026-01-0{day}"), -100)).unwrap();
            }
        }
        let mut seen = Vec::new();
        let mut filter = TransactionFilter {
            limit: Some(4),
            ..Default::default()
        };
        loop {
            let page = list(&conn, &filter).unwrap();
            if page.is_empty() {
                break;
            }
            let last = page.last().unwrap();
            filter.before = Some(PageCursor {
                date: last.date.clone(),
                id: last.id.clone(),
            });
            seen.extend(page.into_iter().map(|t| t.id));
        }
        let all: Vec<String> = list(&conn, &TransactionFilter::default())
            .unwrap()
            .into_iter()
            .map(|t| t.id)
            .collect();
        assert_eq!(seen, all, "same rows, same order, no repeats");
        assert_eq!(
            list_all(&conn, &TransactionFilter::default())
                .unwrap()
                .len(),
            27
        );
    }

    #[test]
    fn summary_keeps_transfers_apart() {
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        let bank = account(&conn, "Bank", "INR", true);
        let usd = account(&conn, "Wallet", "USD", false);
        create(&mut conn, &plain(&bank, "2026-01-01", 100_000)).unwrap();
        create(&mut conn, &plain(&bank, "2026-01-02", -25_050)).unwrap();
        create(&mut conn, &plain(&cash, "2026-01-03", -1_000)).unwrap();
        create(&mut conn, &plain(&usd, "2026-01-03", -1_234)).unwrap();
        create_transfer(&mut conn, &transfer(&bank, &cash, 5_000)).unwrap();

        let all = summary(&conn, &TransactionFilter::default()).unwrap();
        assert_eq!(all.len(), 2);
        let inr = &all[0];
        assert_eq!(inr.currency, "INR");
        assert_eq!(inr.count, 5);
        assert_eq!(inr.income, m(100_000));
        assert_eq!(inr.expense, m(-26_050));
        assert_eq!(inr.transfers, m(0), "both sides of an INR transfer");
        assert_eq!(all[1].currency, "USD");
        assert_eq!(all[1].expense, m(-1_234));

        let bank_only = summary(
            &conn,
            &TransactionFilter {
                account_id: Some(bank.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(bank_only[0].count, 3);
        assert_eq!(bank_only[0].transfers, m(-5_000));
    }

    #[test]
    fn bulk_update_respects_splits_and_transfers() {
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        let bank = account(&conn, "Bank", "INR", true);
        let food = category(&conn, 4);
        let rent = category(&conn, 5);
        let tag = tags::create(
            &conn,
            &TagInput {
                name: "work".into(),
                color: None,
            },
        )
        .unwrap();
        let p1 = create(&mut conn, &plain(&cash, "2026-01-01", -100)).unwrap();
        let mut s = plain(&bank, "2026-01-02", -300);
        s.splits = vec![
            part(-100, Some(food.clone())),
            part(-200, Some(rent.clone())),
        ];
        let split = create(&mut conn, &s).unwrap();
        let [from, _to] = create_transfer(&mut conn, &transfer(&bank, &cash, 700)).unwrap();

        let ids = vec![p1.id.clone(), split.id.clone(), from.id.clone()];
        let result = bulk_update(
            &mut conn,
            &BulkUpdate {
                ids: ids.clone(),
                category_id: Some(rent.clone()),
                cleared: Some(ClearedState::Cleared),
                add_tag_ids: vec![tag.id.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            result,
            BulkResult {
                changed: 1,
                skipped: 2
            },
            "the category applies only to the plain row"
        );
        assert_eq!(get(&conn, &p1.id).unwrap().category_id, Some(rent.clone()));
        let split_after = get(&conn, &split.id).unwrap();
        assert_eq!(split_after.category_id, None);
        assert_eq!(split_after.splits[0].category_id, Some(food));
        assert_eq!(split_after.cleared, ClearedState::Cleared);
        let parts_cleared: i64 = conn
            .query_row(
                "SELECT count(*) FROM transactions WHERE parent_id = ?1 AND cleared = 'cleared'",
                [&split.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(parts_cleared, 2, "split parts follow the parent");
        assert_eq!(get(&conn, &from.id).unwrap().cleared, ClearedState::Cleared);
        for id in &ids {
            assert_eq!(get(&conn, id).unwrap().tag_ids, vec![tag.id.clone()]);
        }
        assert!(violations(&conn).unwrap().is_empty());

        // A split part's id is not a top-level transaction: skipped.
        let part_id = split_after.splits[0].id.clone();
        let r = bulk_update(
            &mut conn,
            &BulkUpdate {
                ids: vec![part_id],
                cleared: Some(ClearedState::Uncleared),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            r,
            BulkResult {
                changed: 0,
                skipped: 1
            }
        );

        // Nothing to change, or contradictory changes, are refused.
        assert!(matches!(
            bulk_update(
                &mut conn,
                &BulkUpdate {
                    ids: ids.clone(),
                    ..Default::default()
                }
            ),
            Err(AppError::Invalid(_))
        ));
        assert!(matches!(
            bulk_update(
                &mut conn,
                &BulkUpdate {
                    ids,
                    category_id: Some(rent.clone()),
                    clear_category: true,
                    ..Default::default()
                }
            ),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn bulk_delete_removes_groups_whole() {
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        let bank = account(&conn, "Bank", "INR", true);
        let p1 = create(&mut conn, &plain(&cash, "2026-01-01", -100)).unwrap();
        let mut s = plain(&bank, "2026-01-02", -300);
        s.splits = vec![part(-100, None), part(-200, None)];
        let split = create(&mut conn, &s).unwrap();
        let [from, to] = create_transfer(&mut conn, &transfer(&bank, &cash, 700)).unwrap();
        let keep = create(&mut conn, &plain(&cash, "2026-01-05", -1)).unwrap();

        let r = bulk_delete(&mut conn, &[p1.id, split.id, from.id, to.id.clone()]).unwrap();
        assert_eq!(
            r,
            BulkResult {
                changed: 3,
                skipped: 1
            },
            "the transfer's other side went with it"
        );
        assert_eq!(row_count(&conn), 1);
        assert_eq!(
            list(&conn, &TransactionFilter::default()).unwrap()[0].id,
            keep.id
        );
        assert!(violations(&conn).unwrap().is_empty());
        assert!(matches!(
            bulk_delete(&mut conn, &[]),
            Err(AppError::Invalid(_))
        ));
    }

    #[test]
    fn reconcile_needs_a_matching_cleared_balance() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let cash = account(&conn, "Cash", "INR", true);
        let mut a = plain(&bank, "2026-01-01", 50_000);
        a.cleared = ClearedState::Cleared;
        create(&mut conn, &a).unwrap();
        let mut s = plain(&bank, "2026-01-05", -3_000);
        s.splits = vec![part(-1_000, None), part(-2_000, None)];
        s.cleared = ClearedState::Cleared;
        let split = create(&mut conn, &s).unwrap();
        let mut t = transfer(&bank, &cash, 7_000);
        t.cleared = ClearedState::Cleared;
        let [from, to] = create_transfer(&mut conn, &t).unwrap();
        let open = create(&mut conn, &plain(&bank, "2026-01-06", -999)).unwrap();
        let later = {
            let mut l = plain(&bank, "2026-04-01", -1);
            l.cleared = ClearedState::Cleared;
            create(&mut conn, &l).unwrap()
        };

        // Opening balance (accounts::tests::input) plus the cleared rows up to 31 March.
        let opening = accounts::get(&conn, &bank).unwrap().opening_balance.minor();
        let expected = opening + 50_000 - 3_000 - 7_000;
        let wrong = reconcile(
            &mut conn,
            &ReconcileInput {
                account_id: bank.clone(),
                statement_date: "2026-03-31".into(),
                statement_balance: m(expected + 999),
            },
        );
        match wrong {
            Err(AppError::Conflict(msg)) => assert!(msg.contains("difference"), "{msg}"),
            other => panic!("expected a conflict, got {other:?}"),
        }

        let ok = reconcile(
            &mut conn,
            &ReconcileInput {
                account_id: bank.clone(),
                statement_date: "2026-03-31".into(),
                statement_balance: m(expected),
            },
        )
        .unwrap();
        assert_eq!(ok.reconciled, 3);
        assert_eq!(
            get(&conn, &split.id).unwrap().cleared,
            ClearedState::Reconciled
        );
        assert_eq!(
            get(&conn, &from.id).unwrap().cleared,
            ClearedState::Reconciled
        );
        assert_eq!(
            get(&conn, &to.id).unwrap().cleared,
            ClearedState::Cleared,
            "other account untouched"
        );
        assert_eq!(
            get(&conn, &open.id).unwrap().cleared,
            ClearedState::Uncleared
        );
        assert_eq!(
            get(&conn, &later.id).unwrap().cleared,
            ClearedState::Cleared,
            "after the statement date"
        );
        let parts: i64 = conn
            .query_row(
                "SELECT count(*) FROM transactions WHERE parent_id = ?1 AND cleared = 'reconciled'",
                [&split.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(parts, 2);
        assert!(violations(&conn).unwrap().is_empty());
    }

    /// 10,000 transactions over three years in two accounts, with payees and categories, as
    /// one bulk insert (the D16 speed check's data set).
    pub(crate) fn ten_thousand(conn: &mut Connection) -> (String, String) {
        let bank = account(conn, "Bank", "INR", true);
        let card = account(conn, "Card", "INR", true);
        let cats: Vec<String> = (0..8).map(|i| category(conn, i)).collect();
        let tx = conn.transaction().unwrap();
        let payees: Vec<String> = (0..60)
            .map(|i| {
                let id = crate::ids::new_id();
                tx.execute(
                    "INSERT INTO payees (id, name) VALUES (?1, ?2)",
                    params![id, format!("Payee {i:02}")],
                )
                .unwrap();
                id
            })
            .collect();
        {
            let mut insert = tx
                .prepare(
                    "INSERT INTO transactions (id, account_id, date, amount, payee_id, category_id, notes, cleared)
                     VALUES (?1, ?2, date('2024-01-01', ?3), ?4, ?5, ?6, ?7, ?8)",
                )
                .unwrap();
            for i in 0..10_000i64 {
                insert
                    .execute(params![
                        crate::ids::new_id(),
                        if i % 3 == 0 { &card } else { &bank },
                        format!("+{} days", i * 1095 / 10_000),
                        -((i * 7919) % 500_000) - 100,
                        payees[(i % 60) as usize],
                        cats[(i % 8) as usize],
                        format!(
                            "note {i} {}",
                            if i % 97 == 0 { "groceries" } else { "misc" }
                        ),
                        if i % 5 == 0 { "uncleared" } else { "cleared" },
                    ])
                    .unwrap();
            }
        }
        tx.commit().unwrap();
        (bank, card)
    }

    fn plan(conn: &Connection, filter: &TransactionFilter) -> String {
        let (sql, args) = list_sql(filter).unwrap();
        conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap()
            .query_map(params_from_iter(args), |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .join(" | ")
    }

    #[test]
    fn register_queries_use_indexes() {
        let mut conn = test_conn();
        let (bank, _) = ten_thousand(&mut conn);
        conn.execute_batch("ANALYZE").unwrap();
        let cursor = Some(PageCursor {
            date: "2025-06-01".into(),
            id: "01900000-0000-7000-8000-000000000000".into(),
        });
        let cases = [
            (
                "all, newest first",
                TransactionFilter::default(),
                "idx_transactions_date",
            ),
            (
                "one account, next page",
                TransactionFilter {
                    account_id: Some(bank.clone()),
                    before: cursor.clone(),
                    ..Default::default()
                },
                "idx_transactions_account_date",
            ),
            (
                "one month",
                TransactionFilter {
                    from_date: Some("2025-03-01".into()),
                    to_date: Some("2025-03-31".into()),
                    ..Default::default()
                },
                "idx_transactions_date",
            ),
        ];
        for (name, filter, index) in cases {
            let plan = plan(&conn, &filter);
            assert!(plan.contains(index), "{name}: {plan}");
            assert!(
                !plan.contains("TEMP B-TREE"),
                "{name} sorts without a temp table: {plan}"
            );
        }
        // A payee or category filter must use its index, not read the whole table.
        for filter in [
            TransactionFilter {
                payee_id: conn
                    .query_row("SELECT id FROM payees LIMIT 1", [], |r| r.get(0))
                    .unwrap(),
                ..Default::default()
            },
            TransactionFilter {
                tag_id: Some(crate::ids::new_id()),
                ..Default::default()
            },
        ] {
            let plan = plan(&conn, &filter);
            assert!(
                plan.contains("USING INDEX") || plan.contains("COVERING INDEX"),
                "{plan}"
            );
        }
    }

    /// Prints the time of the register's queries on 10,000 rows (debug build). Run with
    /// `cargo test --lib -- --ignored --nocapture register_speed`.
    #[test]
    #[ignore = "timing report, not a pass/fail check"]
    fn register_speed() {
        let mut conn = test_conn();
        let (bank, _) = ten_thousand(&mut conn);
        conn.execute_batch("ANALYZE").unwrap();
        let time = |name: &str, f: &dyn Fn() -> usize| {
            let start = std::time::Instant::now();
            let n = f();
            println!(
                "{name}: {n} rows in {:.1} ms",
                start.elapsed().as_secs_f64() * 1000.0
            );
        };
        let page = |filter: TransactionFilter| {
            list(
                &conn,
                &TransactionFilter {
                    limit: Some(200),
                    ..filter
                },
            )
            .unwrap()
            .len()
        };
        time("first page", &|| page(TransactionFilter::default()));
        time("account page", &|| {
            page(TransactionFilter {
                account_id: Some(bank.clone()),
                ..Default::default()
            })
        });
        time("search 'groceries'", &|| {
            page(TransactionFilter {
                search: Some("groceries".into()),
                ..Default::default()
            })
        });
        time("uncleared", &|| {
            page(TransactionFilter {
                cleared: Some(ClearedState::Uncleared),
                ..Default::default()
            })
        });
        time("summary, all", &|| {
            summary(&conn, &TransactionFilter::default()).unwrap().len()
        });
        time("export list, all", &|| {
            list_all(&conn, &TransactionFilter::default())
                .unwrap()
                .len()
        });
    }
}
