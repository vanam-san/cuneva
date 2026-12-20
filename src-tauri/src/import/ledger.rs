//! The database side of import: duplicate detection, preview, commit as one batch, undo, and
//! the import history. Each line gets a stable `import_ref`, so the same statement imported
//! twice is recognised.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::csv::{CsvInfo, CsvMapping};
use super::{
    DateOrder, DecimalSep, Encoding, Format, ImportOptions, Line, Normalized, Parsed, Skipped,
    normalize, parse,
};
use crate::database::repo::rules::Engine;
use crate::database::repo::{categories, in_tx, meta, payees, tags, transactions};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, new_id};
use crate::models::PayeeInput;
use crate::money::Money;
use crate::services::rules::{Current, Mode, Outcome, Subject};

/// Days either side of a line's date in which a row with the same amount is a possible
/// duplicate (D15).
const FUZZY_DAYS: i64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowStatus {
    /// Not in the account yet: imported unless left out.
    New,
    /// Already imported (same bank reference or same content): never imported again.
    Duplicate,
    /// The account has a row with the same amount within three days: left out unless chosen.
    Possible,
    /// In another currency than the account: not imported (foreign entry is Phase 7).
    OtherCurrency,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRow {
    /// Position in `rows`; the wizard sends back the ones to import.
    pub index: usize,
    pub line: usize,
    pub date: String,
    pub amount: Money,
    pub payee: Option<String>,
    pub notes: String,
    pub status: RowStatus,
    /// For a possible duplicate: the date of the existing row it resembles.
    pub match_date: Option<String>,
    pub currency: Option<String>,
    /// Imported unless the user changes it.
    pub include: bool,
    /// The file's category, when it names one Cuneva has.
    pub category_id: Option<String>,
    /// The file's tags that Cuneva has.
    pub tag_ids: Vec<String>,
    /// What the rules set on this line (D17): a payee, a category, tags, and which rules.
    pub rule_payee_id: Option<String>,
    pub rule_category_id: Option<String>,
    pub rule_tag_ids: Vec<String>,
    pub rule_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub format: Format,
    pub encoding: Encoding,
    pub file_name: String,
    pub csv: Option<CsvInfo>,
    pub date_order: DateOrder,
    pub date_orders: Vec<DateOrder>,
    pub decimal: DecimalSep,
    pub file_currency: Option<String>,
    pub account_currency: String,
    pub currency_decimals: u8,
    /// The file states a currency other than the account's: nothing can be imported.
    pub currency_mismatch: bool,
    pub rows: Vec<PreviewRow>,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
    pub new_count: usize,
    pub duplicate_count: usize,
    pub possible_count: usize,
    /// Category names in the file that Cuneva does not have: those rows import uncategorised.
    pub unknown_categories: Vec<String>,
    /// Tag names in the file that Cuneva does not have: they are left off.
    pub unknown_tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub batch_id: String,
    pub imported: usize,
    pub payees_created: usize,
    /// Imported lines a rule changed.
    pub rules_applied: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoResult {
    pub deleted: u32,
    /// Set (and nothing deleted) when some of the batch's transactions were reconciled since
    /// and the user has not confirmed yet.
    pub needs_confirmation: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatch {
    pub id: String,
    pub account_id: String,
    pub source: String,
    pub file_name: String,
    pub row_count: i64,
    pub created_at: String,
    pub undone_at: Option<String>,
    /// Transactions of the batch still in the ledger.
    pub remaining: i64,
}

// ------------------------------------------------------------------------------ helpers

/// The account's name, its currency and that currency's decimals.
fn account_info(conn: &Connection, account_id: &str) -> AppResult<(String, String, u8)> {
    check_id(account_id, "account")?;
    conn.query_row(
        "SELECT a.name, a.currency, c.decimals FROM accounts a
           JOIN currencies c ON c.code = a.currency
          WHERE a.id = ?1",
        [account_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound(format!("account {account_id}")))
}

/// The CSV mapping saved for an account, if any.
pub fn saved_mapping(conn: &Connection, account_id: &str) -> AppResult<Option<CsvMapping>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT mapping FROM import_mappings WHERE account_id = ?1",
            [account_id],
            |r| r.get(0),
        )
        .optional()?;
    // A mapping that no longer reads (an older layout) is ignored, not an error.
    Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
}

fn save_mapping(conn: &Connection, account_id: &str, mapping: &CsvMapping) -> AppResult<()> {
    let json = serde_json::to_string(mapping).map_err(|e| AppError::Invalid(e.to_string()))?;
    conn.execute(
        "INSERT INTO import_mappings (account_id, mapping) VALUES (?1, ?2)
         ON CONFLICT (account_id) DO UPDATE SET mapping = excluded.mapping,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![account_id, json],
    )?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A stable id for each line. The bank's reference when it is present and unique within the
/// file; otherwise a hash of the line's content and how many identical lines came before it
/// (so two equal coffees on one day stay two transactions, and re-importing finds both).
pub fn import_refs(lines: &[Line]) -> Vec<String> {
    let mut ref_count: HashMap<&str, usize> = HashMap::new();
    for line in lines {
        if let Some(r) = &line.reference {
            *ref_count.entry(r.as_str()).or_default() += 1;
        }
    }
    let mut seen: HashMap<String, usize> = HashMap::new();
    lines
        .iter()
        .map(|line| {
            if let Some(r) = &line.reference
                && ref_count.get(r.as_str()) == Some(&1)
                && r.chars().count() <= 190
            {
                return format!("r:{r}");
            }
            let content = format!(
                "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
                line.date,
                line.amount.minor(),
                line.payee.as_deref().unwrap_or(""),
                line.notes,
                line.reference.as_deref().unwrap_or(""),
            );
            let n = seen.entry(content.clone()).or_default();
            *n += 1;
            let digest = Sha256::digest(format!("{content}\u{1f}{n}").as_bytes());
            format!("h:{}", hex(&digest[..16]))
        })
        .collect()
}

fn day_number(date: &str) -> i64 {
    // Days since 0000-03-01 (proleptic Gregorian), enough to compare dates.
    let y: i64 = date[..4].parse().unwrap_or(0);
    let m: i64 = date[5..7].parse().unwrap_or(1);
    let d: i64 = date[8..10].parse().unwrap_or(1);
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1
}

/// Everything the preview and the commit share.
struct Analysis {
    parsed: Parsed,
    normalized: Normalized,
    refs: Vec<String>,
    statuses: Vec<(RowStatus, Option<String>)>,
    currency: String,
    decimals: u8,
    mismatch: bool,
}

fn analyze(
    conn: &Connection,
    account_id: &str,
    file_name: &str,
    bytes: &[u8],
    options: &ImportOptions,
) -> AppResult<Analysis> {
    let (account_name, currency, decimals) = account_info(conn, account_id)?;
    let saved = saved_mapping(conn, account_id)?;
    let parsed = parse(bytes, file_name, options, saved.as_ref())?;
    let mut normalized = normalize(&parsed, options, &currency, decimals);
    // A file that lists several accounts (a Cuneva export): only this account's rows.
    let this_account = account_name.trim().to_lowercase();
    let (mine, others): (Vec<Line>, Vec<Line>) = std::mem::take(&mut normalized.lines)
        .into_iter()
        .partition(|l| {
            l.account
                .as_deref()
                .is_none_or(|a| a.to_lowercase() == this_account)
        });
    normalized.lines = mine;
    if !others.is_empty() {
        normalized.skipped.extend(others.iter().map(|l| Skipped {
            line: l.line,
            reason: format!(
                "for the account “{}”, not this one",
                l.account.as_deref().unwrap_or_default()
            ),
        }));
        normalized.skipped.sort_by_key(|s| s.line);
    }
    let refs = import_refs(&normalized.lines);
    let mismatch = parsed
        .currency
        .as_deref()
        .is_some_and(|c| !c.eq_ignore_ascii_case(&currency));

    // Rows already in the account: by import_ref, and by amount near each date.
    let mut known = HashSet::new();
    {
        let mut stmt = conn.prepare_cached(
            "SELECT 1 FROM transactions WHERE account_id = ?1 AND import_ref = ?2",
        )?;
        for r in &refs {
            if stmt.exists(params![account_id, r])? {
                known.insert(r.clone());
            }
        }
    }
    let mut existing: HashMap<i64, Vec<(i64, String, String)>> = HashMap::new();
    if let (Some(min), Some(max)) = (
        normalized.lines.iter().map(|l| l.date.as_str()).min(),
        normalized.lines.iter().map(|l| l.date.as_str()).max(),
    ) {
        let mut stmt = conn.prepare(
            "SELECT id, date, amount FROM transactions
              WHERE account_id = ?1 AND parent_id IS NULL
                AND date BETWEEN date(?2, '-3 days') AND date(?3, '+3 days')",
        )?;
        let rows = stmt.query_map(params![account_id, min, max], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (id, date, amount) = row?;
            existing
                .entry(amount)
                .or_default()
                .push((day_number(&date), date, id));
        }
    }
    let mut claimed: HashSet<String> = HashSet::new();
    let mut in_file: HashSet<&str> = HashSet::new();
    let statuses = normalized
        .lines
        .iter()
        .zip(&refs)
        .map(|(line, r)| {
            if line.other_currency.is_some() {
                return (RowStatus::OtherCurrency, None);
            }
            if known.contains(r) || !in_file.insert(r.as_str()) {
                return (RowStatus::Duplicate, None);
            }
            let day = day_number(&line.date);
            let best = existing.get(&line.amount.minor()).and_then(|candidates| {
                candidates
                    .iter()
                    .filter(|(d, _, id)| (d - day).abs() <= FUZZY_DAYS && !claimed.contains(id))
                    .min_by_key(|(d, _, _)| (d - day).abs())
            });
            match best {
                Some((_, date, id)) => {
                    claimed.insert(id.clone());
                    (RowStatus::Possible, Some(date.clone()))
                }
                None => (RowStatus::New, None),
            }
        })
        .collect();
    Ok(Analysis {
        parsed,
        normalized,
        refs,
        statuses,
        currency,
        decimals,
        mismatch,
    })
}

// --------------------------------------------------------------------- categories, tags

/// Category and tag names from a file, matched to Cuneva's without regard to case.
struct Names {
    /// `group: category` always; plain `category` when no other group has that name (`None`
    /// marks a name in more than one group).
    categories: HashMap<String, Option<String>>,
    tags: HashMap<String, String>,
}

impl Names {
    fn load(conn: &Connection) -> AppResult<Self> {
        let mut by_name: HashMap<String, Option<String>> = HashMap::new();
        let mut full: HashMap<String, Option<String>> = HashMap::new();
        for group in categories::tree(conn)? {
            for c in group.categories {
                full.insert(
                    format!("{}: {}", group.name, c.name).to_lowercase(),
                    Some(c.id.clone()),
                );
                by_name
                    .entry(c.name.to_lowercase())
                    .and_modify(|id| {
                        if id.as_deref() != Some(c.id.as_str()) {
                            *id = None;
                        }
                    })
                    .or_insert(Some(c.id));
            }
        }
        by_name.extend(full);
        let tags = tags::list(conn)?
            .into_iter()
            .map(|t| (t.name.to_lowercase(), t.id))
            .collect();
        Ok(Self {
            categories: by_name,
            tags,
        })
    }

    fn category(&self, name: Option<&str>) -> Option<String> {
        name.and_then(|n| self.categories.get(&n.to_lowercase()).cloned().flatten())
    }

    fn tag_ids(&self, names: &[String]) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for id in names
            .iter()
            .filter_map(|n| self.tags.get(&n.to_lowercase()))
        {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        ids
    }

    /// What the file sets on a line, as the rules see it: rules only fill what is empty.
    fn current(&self, line: &Line) -> Current {
        Current {
            payee_id: None,
            category_id: self.category(line.category.as_deref()),
            tag_ids: self.tag_ids(&line.tags),
        }
    }
}

// ------------------------------------------------------------------------------ preview

/// The rules on one imported line: matched against the bank's payee text and notes.
/// `current` holds the category and tags the file gives.
fn run_rules(engine: &Engine, account_id: &str, line: &Line, current: &Current) -> Outcome {
    if engine.is_empty() {
        return Outcome::default();
    }
    engine.run(
        &Subject {
            payee_texts: line.payee.clone().into_iter().collect(),
            notes: line.notes.clone(),
            amount: line.amount.minor(),
            account_id: account_id.to_string(),
        },
        current,
        Mode::FillEmpty,
        true,
    )
}

pub fn preview(
    conn: &Connection,
    account_id: &str,
    file_name: &str,
    bytes: &[u8],
    options: &ImportOptions,
) -> AppResult<ImportPreview> {
    let a = analyze(conn, account_id, file_name, bytes, options)?;
    let engine = Engine::load(conn)?;
    let names = Names::load(conn)?;
    let mut unknown_categories: Vec<String> = Vec::new();
    let mut unknown_tags: Vec<String> = Vec::new();
    fn note_unknown(list: &mut Vec<String>, name: &str) {
        let lower = name.to_lowercase();
        if list.len() < 200 && !list.iter().any(|n| n.to_lowercase() == lower) {
            list.push(name.to_string());
        }
    }
    for line in &a.normalized.lines {
        if let Some(c) = &line.category
            && names.category(Some(c)).is_none()
        {
            note_unknown(&mut unknown_categories, c);
        }
        for t in &line.tags {
            if !names.tags.contains_key(&t.to_lowercase()) {
                note_unknown(&mut unknown_tags, t);
            }
        }
    }
    unknown_categories.sort_by_key(|n| n.to_lowercase());
    unknown_tags.sort_by_key(|n| n.to_lowercase());
    let rows: Vec<PreviewRow> = a
        .normalized
        .lines
        .iter()
        .zip(&a.statuses)
        .enumerate()
        .map(|(index, (line, (status, match_date)))| {
            let current = names.current(line);
            let out = run_rules(&engine, account_id, line, &current);
            PreviewRow {
                category_id: current.category_id,
                tag_ids: current.tag_ids,
                index,
                line: line.line,
                date: line.date.clone(),
                amount: line.amount,
                payee: line.payee.clone(),
                notes: line.notes.clone(),
                status: *status,
                match_date: match_date.clone(),
                currency: line.other_currency.clone(),
                include: *status == RowStatus::New && !a.mismatch,
                rule_names: out
                    .rule_ids
                    .iter()
                    .filter_map(|id| engine.rule_name(id).map(str::to_string))
                    .collect(),
                rule_payee_id: out.payee_id,
                rule_category_id: out.category_id,
                rule_tag_ids: out.tag_ids,
            }
        })
        .collect();
    let count = |s: RowStatus| rows.iter().filter(|r| r.status == s).count();
    let mut warnings = a.parsed.warnings.clone();
    if a.normalized.date_orders.len() > 1 {
        warnings
            .push("the dates read correctly in more than one order; check the dates below".into());
    }
    Ok(ImportPreview {
        format: a.parsed.format,
        encoding: a.parsed.encoding,
        file_name: file_name.to_string(),
        csv: a.parsed.csv.clone(),
        date_order: a.normalized.date_order,
        date_orders: a.normalized.date_orders.clone(),
        decimal: a.normalized.decimal,
        file_currency: a.parsed.currency.clone(),
        account_currency: a.currency.clone(),
        currency_decimals: a.decimals,
        currency_mismatch: a.mismatch,
        new_count: count(RowStatus::New),
        duplicate_count: count(RowStatus::Duplicate),
        possible_count: count(RowStatus::Possible),
        unknown_categories,
        unknown_tags,
        rows,
        skipped: a.normalized.skipped.clone(),
        warnings,
    })
}

// ------------------------------------------------------------------------------- commit

/// Import the lines at `include` (indexes from the preview) as one batch. Sure duplicates and
/// lines in another currency are never imported, even when listed.
pub fn commit(
    conn: &mut Connection,
    account_id: &str,
    file_name: &str,
    bytes: &[u8],
    options: &ImportOptions,
    include: &[usize],
) -> AppResult<ImportResult> {
    let a = analyze(conn, account_id, file_name, bytes, options)?;
    if a.mismatch {
        return Err(AppError::Invalid(format!(
            "this statement is in {}, but the account is in {}; choose an account in {}",
            a.parsed.currency.as_deref().unwrap_or("?"),
            a.currency,
            a.parsed.currency.as_deref().unwrap_or("?"),
        )));
    }
    let wanted: HashSet<usize> = include.iter().copied().collect();
    if let Some(bad) = wanted.iter().find(|&&i| i >= a.normalized.lines.len()) {
        return Err(AppError::Invalid(format!(
            "line {bad} is not in this file; preview it again"
        )));
    }
    let chosen: Vec<(&Line, &String)> = a
        .normalized
        .lines
        .iter()
        .zip(&a.refs)
        .zip(&a.statuses)
        .enumerate()
        .filter(|(i, (_, (status, _)))| {
            wanted.contains(i) && matches!(status, RowStatus::New | RowStatus::Possible)
        })
        .map(|(_, ((line, r), _))| (line, r))
        .collect();
    if chosen.is_empty() {
        return Err(AppError::Invalid("there is nothing new to import".into()));
    }
    let mapping = a
        .parsed
        .csv
        .as_ref()
        .map(|c| c.mapping.clone())
        .filter(CsvMapping::is_complete);
    let file_name: String = file_name.chars().take(260).collect();
    in_tx(conn, |tx| {
        let batch_id = new_id();
        tx.execute(
            "INSERT INTO import_batches (id, account_id, source, file_name, row_count)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                batch_id,
                account_id,
                a.parsed.format.as_str(),
                file_name,
                chosen.len() as i64
            ],
        )?;
        let mut payee_ids: HashMap<String, (String, Option<String>)> = HashMap::new();
        let mut created = 0usize;
        let mut find_payee =
            tx.prepare_cached("SELECT id FROM payees WHERE name = ?1 COLLATE NOCASE")?;
        let mut insert = tx.prepare_cached(
            "INSERT INTO transactions (id, account_id, date, amount, payee_id, category_id, notes,
                                       cleared, import_batch_id, import_ref)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )?;
        let engine = Engine::load(tx)?;
        let names = Names::load(tx)?;
        let mut usual: HashMap<String, Option<String>> = HashMap::new();
        let mut add_tag = tx.prepare_cached(
            "INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2)",
        )?;
        let mut ruled = 0usize;
        for (line, import_ref) in &chosen {
            let current = names.current(line);
            let out = run_rules(&engine, account_id, line, &current);
            if !out.rule_ids.is_empty() {
                ruled += 1;
            }
            let (payee_id, category_id) = match (&out.payee_id, &line.payee) {
                // A rule named the payee: the bank's text does not become a payee.
                (Some(id), _) => {
                    if !usual.contains_key(id) {
                        usual.insert(id.clone(), payees::usual_category(tx, id)?);
                    }
                    (Some(id.clone()), usual[id].clone())
                }
                (None, None) => (None, None),
                (None, Some(name)) => {
                    let key = name.to_lowercase();
                    if !payee_ids.contains_key(&key) {
                        let id = match find_payee
                            .query_row([name], |r| r.get::<_, String>(0))
                            .optional()?
                        {
                            Some(id) => id,
                            None => {
                                created += 1;
                                payees::create(
                                    tx,
                                    &PayeeInput {
                                        name: name.clone(),
                                        default_category_id: None,
                                    },
                                )?
                                .id
                            }
                        };
                        let category = payees::usual_category(tx, &id)?;
                        payee_ids.insert(key.clone(), (id, category));
                    }
                    let (id, category) = &payee_ids[&key];
                    (Some(id.clone()), category.clone())
                }
            };
            // The file's category first, then a rule's, then the payee's usual one.
            let category_id = current
                .category_id
                .clone()
                .or_else(|| out.category_id.clone())
                .or(category_id);
            let id = new_id();
            insert.execute(params![
                id,
                account_id,
                line.date,
                line.amount,
                payee_id,
                category_id,
                line.notes,
                line.cleared.as_str(),
                batch_id,
                import_ref,
            ])?;
            for tag_id in current.tag_ids.iter().chain(&out.tag_ids) {
                add_tag.execute(params![id, tag_id])?;
            }
        }
        if let Some(mapping) = &mapping {
            save_mapping(tx, account_id, mapping)?;
        }
        meta::audit(
            tx,
            "import",
            &format!(
                "{} transaction(s) from {} ({})",
                chosen.len(),
                if file_name.is_empty() {
                    "a file"
                } else {
                    &file_name
                },
                a.parsed.format.as_str()
            ),
        )?;
        Ok(ImportResult {
            batch_id,
            imported: chosen.len(),
            payees_created: created,
            rules_applied: ruled,
        })
    })
}

// --------------------------------------------------------------------------------- undo

/// Remove a batch's transactions. If some were reconciled since, nothing is removed until
/// `confirm_reconciled` is true.
pub fn undo(
    conn: &mut Connection,
    batch_id: &str,
    confirm_reconciled: bool,
) -> AppResult<UndoResult> {
    check_id(batch_id, "import")?;
    in_tx(conn, |tx| {
        let undone: Option<Option<String>> = tx
            .query_row(
                "SELECT undone_at FROM import_batches WHERE id = ?1",
                [batch_id],
                |r| r.get(0),
            )
            .optional()?;
        match undone {
            None => return Err(AppError::NotFound(format!("import {batch_id}"))),
            Some(Some(_)) => {
                return Err(AppError::Invalid("this import was already undone".into()));
            }
            Some(None) => {}
        }
        let reconciled: u32 = tx.query_row(
            "SELECT count(*) FROM transactions
              WHERE import_batch_id = ?1 AND parent_id IS NULL AND cleared = 'reconciled'",
            [batch_id],
            |r| r.get(0),
        )?;
        if reconciled > 0 && !confirm_reconciled {
            return Ok(UndoResult {
                deleted: 0,
                needs_confirmation: Some(reconciled),
            });
        }
        let ids: Vec<String> = tx
            .prepare(
                "SELECT id FROM transactions WHERE import_batch_id = ?1 AND parent_id IS NULL",
            )?
            .query_map([batch_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut deleted = 0;
        for id in &ids {
            // A transfer made from an imported row may already be gone with its other side.
            let exists: bool = tx
                .prepare_cached("SELECT 1 FROM transactions WHERE id = ?1")?
                .exists([id])?;
            if exists {
                transactions::delete_one(tx, id)?;
                deleted += 1;
            }
        }
        tx.execute(
            "UPDATE import_batches SET undone_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id = ?1",
            [batch_id],
        )?;
        meta::audit(
            tx,
            "import_undone",
            &format!("{deleted} transaction(s) removed"),
        )?;
        Ok(UndoResult {
            deleted,
            needs_confirmation: None,
        })
    })
}

/// Past imports, newest first, optionally for one account.
pub fn batches(conn: &Connection, account_id: Option<&str>) -> AppResult<Vec<ImportBatch>> {
    if let Some(id) = account_id {
        check_id(id, "account")?;
    }
    let mut stmt = conn.prepare(
        "SELECT b.id, b.account_id, b.source, b.file_name, b.row_count, b.created_at, b.undone_at,
                (SELECT count(*) FROM transactions t
                  WHERE t.import_batch_id = b.id AND t.parent_id IS NULL)
           FROM import_batches b
          WHERE ?1 IS NULL OR b.account_id = ?1
          ORDER BY b.created_at DESC, b.id DESC
          LIMIT 200",
    )?;
    let rows = stmt.query_map([account_id], |r| {
        Ok(ImportBatch {
            id: r.get(0)?,
            account_id: r.get(1)?,
            source: r.get(2)?,
            file_name: r.get(3)?,
            row_count: r.get(4)?,
            created_at: r.get(5)?,
            undone_at: r.get(6)?,
            remaining: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
