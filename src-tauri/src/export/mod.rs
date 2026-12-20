//! Transaction export (Phase 5): CSV, JSON and XLSX of the transactions matching a filter.
//!
//! CSV and XLSX have one row per ledger line: a split becomes one row per part (so amounts
//! still add up), each with the split's id. JSON keeps the structure, with splits nested.
//! Amounts are exact decimal text from integer minor units; JSON also has the minor units.

pub mod report;
pub mod xlsx;

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::database::repo::{accounts, categories, payees, tags, transactions};
use crate::error::{AppError, AppResult};
use crate::models::{Transaction, TransactionFilter};
use crate::money::Money;
use xlsx::Cell;

/// The JSON export's format name and version.
pub const JSON_FORMAT: &str = "cuneva-transactions";
pub const JSON_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Csv,
    Json,
    Xlsx,
}

/// Column headers of the CSV and XLSX exports.
pub const HEADER: [&str; 12] = [
    "Date",
    "Account",
    "Payee",
    "Category",
    "Amount",
    "Currency",
    "Cleared",
    "Notes",
    "Tags",
    "Transfer account",
    "Split",
    "Transaction ID",
];

/// Names for the ids in the exported transactions.
struct Names {
    accounts: HashMap<String, (String, String, u8)>,
    categories: HashMap<String, String>,
    payees: HashMap<String, String>,
    tags: HashMap<String, String>,
}

impl Names {
    fn load(conn: &Connection) -> AppResult<Self> {
        let decimals: HashMap<String, u8> = conn
            .prepare("SELECT code, decimals FROM currencies")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(Self {
            accounts: accounts::list(conn, true)?
                .into_iter()
                .map(|a| {
                    let d = decimals.get(&a.currency).copied().unwrap_or(2);
                    (a.id, (a.name, a.currency, d))
                })
                .collect(),
            categories: categories::tree(conn)?
                .into_iter()
                .flat_map(|g| {
                    let group = g.name;
                    g.categories
                        .into_iter()
                        .map(move |c| (c.id, format!("{group}: {}", c.name)))
                })
                .collect(),
            payees: payees::list(conn)?
                .into_iter()
                .map(|p| (p.id, p.name))
                .collect(),
            tags: tags::list(conn)?
                .into_iter()
                .map(|t| (t.id, t.name))
                .collect(),
        })
    }

    fn account(&self, id: &str) -> (&str, &str, u8) {
        self.accounts
            .get(id)
            .map_or(("", "", 2), |(n, c, d)| (n.as_str(), c.as_str(), *d))
    }

    fn of<'a>(map: &'a HashMap<String, String>, id: Option<&String>) -> &'a str {
        id.and_then(|i| map.get(i)).map_or("", String::as_str)
    }
}

/// One flat line for CSV and XLSX.
struct FlatRow {
    date: String,
    account: String,
    payee: String,
    category: String,
    amount: String,
    decimals: u8,
    currency: String,
    cleared: String,
    notes: String,
    tags: String,
    transfer: String,
    split: String,
    id: String,
}

fn flatten(list: &[Transaction], names: &Names) -> Vec<FlatRow> {
    let mut out = Vec::with_capacity(list.len());
    for t in list {
        let (account, currency, decimals) = names.account(&t.account_id);
        let tag_names = t
            .tag_ids
            .iter()
            .filter_map(|id| names.tags.get(id).cloned())
            .collect::<Vec<_>>()
            .join(", ");
        let transfer = t
            .transfer_account_id
            .as_deref()
            .map_or("", |id| names.account(id).0)
            .to_string();
        let base = |amount: Money,
                    payee: Option<&String>,
                    category: Option<&String>,
                    notes: &str,
                    split: String| FlatRow {
            date: t.date.clone(),
            account: account.to_string(),
            payee: Names::of(&names.payees, payee).to_string(),
            category: Names::of(&names.categories, category).to_string(),
            amount: amount.format(decimals),
            decimals,
            currency: currency.to_string(),
            cleared: t.cleared.as_str().to_string(),
            notes: notes.to_string(),
            tags: tag_names.clone(),
            transfer: transfer.clone(),
            split,
            id: t.id.clone(),
        };
        if t.splits.is_empty() {
            out.push(base(
                t.amount,
                t.payee_id.as_ref(),
                t.category_id.as_ref(),
                &t.notes,
                String::new(),
            ));
        } else {
            let n = t.splits.len();
            for (i, part) in t.splits.iter().enumerate() {
                let notes = if part.notes.is_empty() {
                    &t.notes
                } else {
                    &part.notes
                };
                out.push(base(
                    part.amount,
                    part.payee_id.as_ref().or(t.payee_id.as_ref()),
                    part.category_id.as_ref(),
                    notes,
                    format!("{} of {n}", i + 1),
                ));
            }
        }
    }
    out
}

/// Escape one CSV field (RFC 4180). Text that a spreadsheet would run as a formula gets a
/// leading apostrophe; amounts are written as plain numbers and are not changed.
pub fn csv_field(text: &str, is_number: bool) -> String {
    let mut value = text.to_string();
    if !is_number && value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        value.insert(0, '\'');
    }
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

fn to_csv(rows: &[FlatRow]) -> Vec<u8> {
    // A byte-order mark lets spreadsheet apps detect UTF-8 (₹, é, 漢).
    let mut out = String::from("\u{feff}");
    out.push_str(
        &HEADER
            .iter()
            .map(|h| csv_field(h, false))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push_str("\r\n");
    for r in rows {
        let cells = [
            (&r.date, false),
            (&r.account, false),
            (&r.payee, false),
            (&r.category, false),
            (&r.amount, true),
            (&r.currency, false),
            (&r.cleared, false),
            (&r.notes, false),
            (&r.tags, false),
            (&r.transfer, false),
            (&r.split, false),
            (&r.id, false),
        ];
        out.push_str(
            &cells
                .iter()
                .map(|(v, n)| csv_field(v, *n))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push_str("\r\n");
    }
    out.into_bytes()
}

fn to_xlsx(rows: &[FlatRow]) -> AppResult<Vec<u8>> {
    let text = |s: &str| {
        if s.is_empty() {
            Cell::Empty
        } else {
            Cell::Text(s.to_string())
        }
    };
    let cells: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::Date(r.date.clone()),
                text(&r.account),
                text(&r.payee),
                text(&r.category),
                Cell::Number(r.amount.clone(), r.decimals),
                text(&r.currency),
                text(&r.cleared),
                text(&r.notes),
                text(&r.tags),
                text(&r.transfer),
                text(&r.split),
                text(&r.id),
            ]
        })
        .collect();
    xlsx::workbook("Transactions", &HEADER, &cells)
}

fn to_json(conn: &Connection, list: &[Transaction], names: &Names) -> AppResult<Vec<u8>> {
    let exported_at: String =
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| {
            r.get(0)
        })?;
    let opt =
        |map: &HashMap<String, String>, id: Option<&String>| id.and_then(|i| map.get(i)).cloned();
    let items: Vec<serde_json::Value> = list
        .iter()
        .map(|t| {
            let (account, currency, decimals) = names.account(&t.account_id);
            json!({
                "id": t.id,
                "date": t.date,
                "account": { "id": t.account_id, "name": account, "currency": currency },
                "amount": t.amount.format(decimals),
                "amountMinor": t.amount.minor(),
                "payee": opt(&names.payees, t.payee_id.as_ref()),
                "category": opt(&names.categories, t.category_id.as_ref()),
                "notes": t.notes,
                "cleared": t.cleared.as_str(),
                "tags": t.tag_ids.iter().filter_map(|id| names.tags.get(id)).collect::<Vec<_>>(),
                "transferAccount": t.transfer_account_id.as_deref().map(|id| names.account(id).0),
                "foreign": t.foreign.as_ref().map(|f| json!({
                    "amountMinor": f.amount.minor(),
                    "currency": f.currency,
                    "rate": f.rate.as_str(),
                })),
                "splits": t.splits.iter().map(|s| json!({
                    "amount": s.amount.format(decimals),
                    "amountMinor": s.amount.minor(),
                    "category": opt(&names.categories, s.category_id.as_ref()),
                    "payee": opt(&names.payees, s.payee_id.as_ref()),
                    "notes": s.notes,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let doc = json!({
        "format": JSON_FORMAT,
        "version": JSON_VERSION,
        "appVersion": env!("CARGO_PKG_VERSION"),
        "exportedAt": exported_at,
        "count": items.len(),
        "transactions": items,
    });
    serde_json::to_vec_pretty(&doc).map_err(|e| AppError::Invalid(e.to_string()))
}

/// The bytes of an export and how many transactions it holds.
pub fn export(
    conn: &Connection,
    format: ExportFormat,
    filter: &TransactionFilter,
) -> AppResult<(Vec<u8>, usize)> {
    let list = transactions::list_all(conn, filter)?;
    let names = Names::load(conn)?;
    let bytes = match format {
        ExportFormat::Csv => to_csv(&flatten(&list, &names)),
        ExportFormat::Xlsx => to_xlsx(&flatten(&list, &names))?,
        ExportFormat::Json => to_json(conn, &list, &names)?,
    };
    Ok((bytes, list.len()))
}

#[cfg(test)]
mod tests;
