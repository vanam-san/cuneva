//! Exchange-rate import from a CSV file the user downloaded and picked by hand (Phase 7).
//! Nothing is fetched: Cuneva never goes online.
//!
//! Three layouts are read:
//! * **List** — one rate per line: `date, currency, rate`, the rate being base-currency units
//!   for one unit of the currency (`2026-12-01, USD, 83.20`).
//! * **Per unit** — a date column and one column per currency, each value in base-currency units
//!   (the layout of the RBI reference-rate download). A column whose heading says 100
//!   (`JPY 100`, `YEN (per 100)`) or is called `YEN` is quoted for 100 units; that can be
//!   changed in the preview.
//! * **Cross** — a date column and one column per currency, every value quoted against another
//!   currency, with a column for the base currency too (the ECB euro reference-rate file:
//!   `1 EUR = 1.0850 USD`, `1 EUR = 90.50 INR`). Then 1 USD = 90.50 / 1.0850 INR and
//!   1 EUR = 90.50 INR. Divisions are exact and rounded half-even to 12 decimal places.
//!
//! Empty cells and `N/A` are skipped. A currency that is not switched on in Settings is left
//! out unless asked for (then it is switched on when the rates are saved). The rate for a day
//! that already has one replaces it; the same rate again changes nothing.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::csv::detect_delimiter;
use super::text::{self, DateOrder, detect_order, parse_date};
use super::{MAX_FILE_BYTES, Skipped};
use crate::database::repo::{currencies, in_tx, meta};
use crate::error::{AppError, AppResult};
use crate::money::Rate;

/// Most rates read from one file.
pub const MAX_RATES: usize = 200_000;
/// Rows shown in the preview.
const PREVIEW_ROWS: usize = 300;
/// Skipped lines listed in the preview.
const SKIPPED_SHOWN: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RateLayout {
    List,
    PerUnit,
    Cross,
}

/// Choices from the preview. Anything left out is detected.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RateImportOptions {
    pub layout: Option<RateLayout>,
    pub date_order: Option<DateOrder>,
    /// Cross layout: the currency the columns are quoted against. Default EUR.
    pub quote_currency: Option<String>,
    /// Per-unit layout: currency → how many units a value is for (1 or 100).
    pub units: BTreeMap<String, u32>,
    /// Also import currencies that are switched off (and switch them on).
    pub include_disabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RateChange {
    New,
    Replaces,
    Same,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateRow {
    pub currency: String,
    pub date: String,
    pub rate: Rate,
    pub change: RateChange,
    /// The rate saved for that day now, when it differs.
    pub previous: Option<Rate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyCount {
    pub currency: String,
    pub count: u32,
    /// Quoted for this many units (per-unit layout).
    pub units: u32,
    pub first_date: String,
    pub last_date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateImportPreview {
    pub layout: RateLayout,
    pub date_order: DateOrder,
    pub encoding: text::Encoding,
    pub base_currency: String,
    pub quote_currency: Option<String>,
    pub total: u32,
    pub new_count: u32,
    pub replace_count: u32,
    pub same_count: u32,
    pub currencies: Vec<CurrencyCount>,
    /// The first rows, for a look before saving.
    pub rows: Vec<RateRow>,
    pub skipped: Vec<Skipped>,
    pub skipped_count: u32,
    /// Known currencies left out because they are switched off.
    pub not_enabled: Vec<String>,
    /// Column headings or codes that are not ISO 4217 currencies Cuneva knows.
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateImportResult {
    pub added: u32,
    pub replaced: u32,
    pub unchanged: u32,
    pub enabled: Vec<String>,
}

/// A cell as a currency code: `USD`, `usd`, `USD/INR`, `JPY 100`, `YEN`. Returns the code and
/// how many units the heading says the value is for.
fn heading_currency(cell: &str) -> Option<(String, u32)> {
    let upper = cell.trim().to_ascii_uppercase();
    let letters: String = upper
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let units = if upper.contains("100") { 100 } else { 1 };
    match letters.as_str() {
        // RBI calls the yen "YEN" and quotes it per 100.
        "YEN" => Some(("JPY".into(), 100)),
        code if code.len() == 3 => Some((code.to_string(), units)),
        _ => None,
    }
}

fn is_date_heading(cell: &str) -> bool {
    let c = cell.trim().to_ascii_lowercase();
    c == "date" || c.contains("date") || c == "day" || c == "time_period" || c == "datum"
}

/// A rate cell as written: `83.2`, ` 83.20 `, `83,20` (decimal comma). Empty and N/A: `None`.
fn rate_cell(raw: &str, comma_decimal: bool) -> Option<Result<Rate, String>> {
    let t = raw.trim().replace([' ', '\u{a0}'], "");
    if t.is_empty()
        || t == "-"
        || t.eq_ignore_ascii_case("n/a")
        || t.eq_ignore_ascii_case("na")
        || t.eq_ignore_ascii_case("nan")
    {
        return None;
    }
    let t = if comma_decimal && !t.contains('.') {
        t.replace(',', ".")
    } else {
        t.replace(',', "")
    };
    Some(Rate::parse(&t).map_err(|e| e.to_string()))
}

struct Table {
    header_line: usize,
    header: Vec<String>,
    rows: Vec<(usize, Vec<String>)>,
    comma_decimal: bool,
    encoding: text::Encoding,
}

fn read_table(bytes: &[u8]) -> AppResult<Table> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AppError::Invalid("the file is larger than 20 MB".into()));
    }
    let (text, encoding) = text::decode(bytes);
    let delimiter = detect_delimiter(&text);
    let mut reader = ::csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter as u8)
        .from_reader(text.as_bytes());
    let mut records: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, record) in reader.records().enumerate() {
        let record =
            record.map_err(|e| AppError::Invalid(format!("the file is not a CSV table: {e}")))?;
        let line = record.position().map_or(i + 1, |p| p.line() as usize);
        let cells: Vec<String> = record.iter().map(|c| c.trim().to_string()).collect();
        if cells.iter().all(String::is_empty) {
            continue;
        }
        records.push((line, cells));
        if records.len() > MAX_RATES + 1 {
            return Err(AppError::Invalid(format!(
                "the file has more than {MAX_RATES} lines; split it"
            )));
        }
    }
    // The heading row is the first one with a date heading or two currency codes.
    let start = records
        .iter()
        .position(|(_, cells)| {
            cells.iter().any(|c| is_date_heading(c))
                || cells
                    .iter()
                    .filter(|c| heading_currency(c).is_some())
                    .count()
                    >= 2
        })
        .ok_or_else(|| {
            AppError::Invalid(
                "no heading row with a date column and currency columns was found".into(),
            )
        })?;
    let (header_line, header) = records[start].clone();
    let rows = records.split_off(start + 1);
    Ok(Table {
        header_line,
        header,
        rows,
        comma_decimal: delimiter != ',',
        encoding,
    })
}

/// A rate read from the file, before it is checked against the data file.
struct Found {
    currency: String,
    date: String,
    rate: Rate,
}

struct Parsed {
    layout: RateLayout,
    date_order: DateOrder,
    encoding: text::Encoding,
    quote: Option<String>,
    units: BTreeMap<String, u32>,
    found: Vec<Found>,
    skipped: Vec<Skipped>,
    unknown: Vec<String>,
}

fn parse(
    bytes: &[u8],
    options: &RateImportOptions,
    base: &str,
    known: &HashMap<String, bool>,
) -> AppResult<Parsed> {
    let table = read_table(bytes)?;
    let lower: Vec<String> = table
        .header
        .iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();
    let find = |words: &[&str]| {
        lower
            .iter()
            .position(|h| words.iter().any(|w| h.contains(w)))
    };
    let date_col = lower.iter().position(|h| is_date_heading(h)).unwrap_or(0);
    let list_cols = match (find(&["currency", "code"]), find(&["rate", "value"])) {
        (Some(c), Some(r)) if c != r && c != date_col && r != date_col => Some((c, r)),
        _ => None,
    };
    let mut header_unknown = Vec::new();
    let currency_cols: Vec<(usize, String, u32)> = table
        .header
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != date_col)
        .filter_map(|(i, h)| {
            if h.trim().is_empty() {
                return None;
            }
            match heading_currency(h) {
                Some((code, units)) if known.contains_key(&code) => Some((i, code, units)),
                _ => {
                    header_unknown.push(h.trim().to_string());
                    None
                }
            }
        })
        .collect();
    let has_base = currency_cols.iter().any(|(_, c, _)| c == base);
    let layout = options.layout.unwrap_or(if list_cols.is_some() {
        RateLayout::List
    } else if has_base {
        RateLayout::Cross
    } else {
        RateLayout::PerUnit
    });
    let mut unknown = if layout == RateLayout::List {
        Vec::new()
    } else {
        header_unknown
    };

    let dates: Vec<&str> = table
        .rows
        .iter()
        .filter_map(|(_, cells)| cells.get(date_col).map(String::as_str))
        .take(500)
        .collect();
    let date_order = options
        .date_order
        .unwrap_or_else(|| detect_order(dates.iter().copied(), DateOrder::Dmy)[0]);

    let mut found = Vec::new();
    let mut skipped = Vec::new();
    let mut skip = |line: usize, reason: String| skipped.push(Skipped { line, reason });
    let mut units_used: BTreeMap<String, u32> = BTreeMap::new();
    let quote = match layout {
        RateLayout::Cross => Some(
            options
                .quote_currency
                .clone()
                .unwrap_or_else(|| "EUR".into())
                .to_ascii_uppercase(),
        ),
        _ => None,
    };
    if let Some(q) = &quote {
        if !known.contains_key(q) {
            return Err(AppError::Invalid(format!("{q} is not a known currency")));
        }
        if !has_base {
            return Err(AppError::Invalid(format!(
                "a file quoted against {q} needs a {base} column to work out rates in {base}"
            )));
        }
    }
    if layout == RateLayout::List && list_cols.is_none() {
        return Err(AppError::Invalid(
            "a list of rates needs a currency column and a rate column".into(),
        ));
    }
    if layout != RateLayout::List && currency_cols.is_empty() {
        return Err(AppError::Invalid(
            "no currency columns were found (headings such as USD, EUR, GBP)".into(),
        ));
    }

    for (line, cells) in &table.rows {
        let line = *line;
        let raw_date = cells.get(date_col).map(String::as_str).unwrap_or("");
        let Some(date) = parse_date(raw_date, date_order) else {
            skip(line, format!("“{raw_date}” is not a date"));
            continue;
        };
        match layout {
            RateLayout::List => {
                let (c, r) = list_cols.expect("checked above");
                let raw_code = cells.get(c).map(String::as_str).unwrap_or("");
                let Some((code, _)) = heading_currency(raw_code) else {
                    skip(line, format!("“{raw_code}” is not a currency code"));
                    continue;
                };
                if !known.contains_key(&code) {
                    if !unknown.contains(&code) {
                        unknown.push(code);
                    }
                    continue;
                }
                match rate_cell(
                    cells.get(r).map(String::as_str).unwrap_or(""),
                    table.comma_decimal,
                ) {
                    None => skip(line, "no rate".into()),
                    Some(Err(e)) => skip(line, e),
                    Some(Ok(rate)) => found.push(Found {
                        currency: code,
                        date,
                        rate,
                    }),
                }
            }
            RateLayout::PerUnit => {
                for (col, code, heading_units) in &currency_cols {
                    if code == base {
                        continue;
                    }
                    let units = options.units.get(code).copied().unwrap_or(*heading_units);
                    units_used.insert(code.clone(), units);
                    match rate_cell(
                        cells.get(*col).map(String::as_str).unwrap_or(""),
                        table.comma_decimal,
                    ) {
                        None => {}
                        Some(Err(e)) => skip(line, format!("{code}: {e}")),
                        Some(Ok(rate)) => match rate.per_unit(units) {
                            Ok(rate) => found.push(Found {
                                currency: code.clone(),
                                date: date.clone(),
                                rate,
                            }),
                            Err(e) => skip(line, format!("{code}: {e}")),
                        },
                    }
                }
            }
            RateLayout::Cross => {
                let q = quote.as_deref().expect("set for cross");
                let base_col = currency_cols
                    .iter()
                    .find(|(_, c, _)| c == base)
                    .map(|(i, _, _)| *i)
                    .expect("checked above");
                let base_rate = match rate_cell(
                    cells.get(base_col).map(String::as_str).unwrap_or(""),
                    table.comma_decimal,
                ) {
                    Some(Ok(r)) => r,
                    None => {
                        skip(line, format!("no {base} rate on this day"));
                        continue;
                    }
                    Some(Err(e)) => {
                        skip(line, format!("{base}: {e}"));
                        continue;
                    }
                };
                // 1 quote currency = base_rate base units.
                if q != base {
                    found.push(Found {
                        currency: q.to_string(),
                        date: date.clone(),
                        rate: base_rate.clone(),
                    });
                }
                for (col, code, _) in &currency_cols {
                    if code == base || code == q {
                        continue;
                    }
                    match rate_cell(
                        cells.get(*col).map(String::as_str).unwrap_or(""),
                        table.comma_decimal,
                    ) {
                        None => {}
                        Some(Err(e)) => skip(line, format!("{code}: {e}")),
                        Some(Ok(per_quote)) => match base_rate.divide(&per_quote) {
                            Ok(rate) => found.push(Found {
                                currency: code.clone(),
                                date: date.clone(),
                                rate,
                            }),
                            Err(e) => skip(line, format!("{code}: {e}")),
                        },
                    }
                }
            }
        }
        if found.len() > MAX_RATES {
            return Err(AppError::Invalid(format!(
                "the file has more than {MAX_RATES} rates; split it"
            )));
        }
    }
    if found.is_empty() && skipped.is_empty() && table.rows.is_empty() {
        return Err(AppError::Invalid(format!(
            "the file has a heading on line {} but no rates under it",
            table.header_line
        )));
    }
    Ok(Parsed {
        layout,
        date_order,
        encoding: table.encoding,
        quote,
        units: units_used,
        found,
        skipped,
        unknown,
    })
}

/// What saving would do, row by row.
struct Plan {
    parsed: Parsed,
    base: String,
    rows: Vec<RateRow>,
    not_enabled: Vec<String>,
}

fn plan(conn: &Connection, bytes: &[u8], options: &RateImportOptions) -> AppResult<Plan> {
    let base = currencies::base(conn)?.code;
    let known: HashMap<String, bool> = currencies::list(conn)?
        .into_iter()
        .map(|c| (c.code, c.enabled))
        .collect();
    let parsed = parse(bytes, options, &base, &known)?;
    let existing: HashMap<(String, String), Rate> = currencies::list_rates(conn, None)?
        .into_iter()
        .filter(|r| r.to_currency == base)
        .map(|r| ((r.from_currency, r.date), r.rate))
        .collect();
    let mut not_enabled = Vec::new();
    // The last value for a (currency, day) in the file wins.
    let mut chosen: BTreeMap<(String, String), Rate> = BTreeMap::new();
    for f in &parsed.found {
        if f.currency == base {
            continue;
        }
        if !known.get(&f.currency).copied().unwrap_or(false) && !options.include_disabled {
            if !not_enabled.contains(&f.currency) {
                not_enabled.push(f.currency.clone());
            }
            continue;
        }
        chosen.insert((f.currency.clone(), f.date.clone()), f.rate.clone());
    }
    not_enabled.sort();
    let rows = chosen
        .into_iter()
        .map(|((currency, date), rate)| {
            let previous = existing.get(&(currency.clone(), date.clone())).cloned();
            let change = match &previous {
                None => RateChange::New,
                Some(p) if *p == rate => RateChange::Same,
                Some(_) => RateChange::Replaces,
            };
            RateRow {
                previous: previous.filter(|p| *p != rate),
                currency,
                date,
                rate,
                change,
            }
        })
        .collect();
    Ok(Plan {
        parsed,
        base,
        rows,
        not_enabled,
    })
}

/// Read a rate file and show what importing it would do. Nothing is saved.
pub fn preview(
    conn: &Connection,
    bytes: &[u8],
    options: &RateImportOptions,
) -> AppResult<RateImportPreview> {
    let Plan {
        parsed,
        base,
        rows,
        not_enabled,
    } = plan(conn, bytes, options)?;
    let count = |c: RateChange| rows.iter().filter(|r| r.change == c).count() as u32;
    let mut per: BTreeMap<String, CurrencyCount> = BTreeMap::new();
    for r in &rows {
        let entry = per
            .entry(r.currency.clone())
            .or_insert_with(|| CurrencyCount {
                currency: r.currency.clone(),
                count: 0,
                units: parsed.units.get(&r.currency).copied().unwrap_or(1),
                first_date: r.date.clone(),
                last_date: r.date.clone(),
            });
        entry.count += 1;
        if r.date < entry.first_date {
            entry.first_date = r.date.clone();
        }
        if r.date > entry.last_date {
            entry.last_date = r.date.clone();
        }
    }
    let mut shown = rows.clone();
    // Newest first, then by currency.
    shown.sort_by(|a, b| b.date.cmp(&a.date).then(a.currency.cmp(&b.currency)));
    shown.truncate(PREVIEW_ROWS);
    Ok(RateImportPreview {
        layout: parsed.layout,
        date_order: parsed.date_order,
        encoding: parsed.encoding,
        base_currency: base,
        quote_currency: parsed.quote,
        total: rows.len() as u32,
        new_count: count(RateChange::New),
        replace_count: count(RateChange::Replaces),
        same_count: count(RateChange::Same),
        currencies: per.into_values().collect(),
        rows: shown,
        skipped_count: parsed.skipped.len() as u32,
        skipped: parsed.skipped.into_iter().take(SKIPPED_SHOWN).collect(),
        not_enabled,
        unknown: parsed.unknown,
    })
}

/// Save every new or changed rate from the file in one transaction.
pub fn commit(
    conn: &mut Connection,
    bytes: &[u8],
    options: &RateImportOptions,
    file_name: &str,
) -> AppResult<RateImportResult> {
    let Plan { base, rows, .. } = plan(conn, bytes, options)?;
    if rows.is_empty() {
        return Err(AppError::Invalid("the file has no rates to import".into()));
    }
    in_tx(conn, |tx| {
        let mut result = RateImportResult {
            added: 0,
            replaced: 0,
            unchanged: 0,
            enabled: Vec::new(),
        };
        for code in rows.iter().map(|r| r.currency.as_str()) {
            if !result.enabled.iter().any(|c| c == code) && !currencies::get(tx, code)?.enabled {
                currencies::set_enabled(tx, code, true)?;
                result.enabled.push(code.to_string());
            }
        }
        let mut stmt = tx.prepare(&format!(
            "INSERT INTO exchange_rates (id, from_currency, to_currency, date, rate)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (from_currency, to_currency, date)
             DO UPDATE SET rate = excluded.rate, updated_at = {}",
            crate::database::repo::NOW
        ))?;
        for row in &rows {
            match row.change {
                RateChange::Same => {
                    result.unchanged += 1;
                    continue;
                }
                RateChange::New => result.added += 1,
                RateChange::Replaces => result.replaced += 1,
            }
            stmt.execute(params![
                crate::ids::new_id(),
                row.currency,
                base,
                row.date,
                row.rate.as_str()
            ])?;
        }
        drop(stmt);
        let name: String = file_name.chars().take(100).collect();
        meta::audit(
            tx,
            "rate_import",
            &format!(
                "{name}: {} added, {} replaced, {} unchanged",
                result.added, result.replaced, result.unchanged
            ),
        )?;
        Ok(result)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::test_conn;

    const LIST: &[u8] = include_bytes!("../../tests/fixtures/rates/rates-list.csv");
    const RBI: &[u8] = include_bytes!("../../tests/fixtures/rates/rbi-reference.csv");
    const ECB: &[u8] = include_bytes!("../../tests/fixtures/rates/ecb-eurofxref.csv");

    fn rate_of(conn: &Connection, code: &str, date: &str) -> String {
        currencies::find_rate(conn, code, "INR", date)
            .unwrap()
            .filter(|r| r.date == date)
            .map(|r| r.rate.to_string())
            .unwrap_or_default()
    }

    fn enable(conn: &Connection, codes: &[&str]) {
        for c in codes {
            currencies::set_enabled(conn, c, true).unwrap();
        }
    }

    #[test]
    fn list_layout() {
        let mut conn = test_conn();
        enable(&conn, &["USD", "EUR", "GBP"]);
        let p = preview(&conn, LIST, &RateImportOptions::default()).unwrap();
        assert_eq!(p.layout, RateLayout::List);
        assert_eq!(p.date_order, DateOrder::Ymd);
        assert_eq!((p.total, p.new_count), (5, 5));
        assert_eq!(
            p.skipped_count, 2,
            "a bad rate and a bad date: {:?}",
            p.skipped
        );
        assert_eq!(p.not_enabled, vec!["AED"]);
        assert_eq!(p.unknown, vec!["XYZ"]);
        let r = commit(
            &mut conn,
            LIST,
            &RateImportOptions::default(),
            "rates-list.csv",
        )
        .unwrap();
        assert_eq!((r.added, r.replaced, r.unchanged), (5, 0, 0));
        assert_eq!(rate_of(&conn, "USD", "2026-12-01"), "83.2");
        assert_eq!(rate_of(&conn, "USD", "2026-12-02"), "83.35");
        // Importing again changes nothing; with AED it is switched on and added.
        let again = preview(&conn, LIST, &RateImportOptions::default()).unwrap();
        assert_eq!((again.new_count, again.same_count), (0, 5));
        let with_aed = RateImportOptions {
            include_disabled: true,
            ..Default::default()
        };
        let r = commit(&mut conn, LIST, &with_aed, "rates-list.csv").unwrap();
        assert_eq!(
            (r.added, r.unchanged, r.enabled.clone()),
            (1, 5, vec!["AED".to_string()])
        );
        assert_eq!(rate_of(&conn, "AED", "2026-12-01"), "22.65");
    }

    #[test]
    fn rbi_layout_quotes_yen_per_100() {
        let mut conn = test_conn();
        enable(&conn, &["USD", "GBP", "EUR", "JPY"]);
        let p = preview(&conn, RBI, &RateImportOptions::default()).unwrap();
        assert_eq!(p.layout, RateLayout::PerUnit);
        assert_eq!(p.date_order, DateOrder::Dmy);
        assert_eq!(p.total, 11, "3 days × 4 currencies, one cell empty");
        let jpy = p.currencies.iter().find(|c| c.currency == "JPY").unwrap();
        assert_eq!((jpy.units, jpy.count), (100, 3));
        commit(&mut conn, RBI, &RateImportOptions::default(), "rbi.csv").unwrap();
        assert_eq!(rate_of(&conn, "USD", "2026-12-01"), "83.2");
        assert_eq!(rate_of(&conn, "JPY", "2026-12-01"), "0.5612");
        assert_eq!(rate_of(&conn, "GBP", "2026-12-03"), "105.3");
        assert_eq!(rate_of(&conn, "EUR", "2026-12-02"), "", "the empty cell");
        // Changing a rate replaces it, for that day only.
        let mut per_one = RateImportOptions::default();
        per_one.units.insert("JPY".into(), 1);
        let p = preview(&conn, RBI, &per_one).unwrap();
        assert_eq!((p.replace_count, p.same_count), (3, 8));
    }

    #[test]
    fn ecb_layout_crosses_through_the_euro() {
        let mut conn = test_conn();
        enable(&conn, &["USD", "EUR", "JPY", "GBP"]);
        let p = preview(&conn, ECB, &RateImportOptions::default()).unwrap();
        assert_eq!(p.layout, RateLayout::Cross);
        assert_eq!(p.quote_currency.as_deref(), Some("EUR"));
        assert_eq!(p.date_order, DateOrder::Ymd);
        // 2 Dec: EUR, USD, JPY, GBP; 1 Dec: EUR, USD, GBP (JPY N/A). CHF is switched off.
        assert_eq!(p.total, 7);
        assert_eq!(p.not_enabled, vec!["CHF"]);
        commit(
            &mut conn,
            ECB,
            &RateImportOptions::default(),
            "eurofxref.csv",
        )
        .unwrap();
        assert_eq!(rate_of(&conn, "EUR", "2026-12-02"), "90.5");
        // 90.50 / 1.0850 and 90.50 / 162.50, half-even to 12 places.
        assert_eq!(rate_of(&conn, "USD", "2026-12-02"), "83.410138248848");
        assert_eq!(rate_of(&conn, "JPY", "2026-12-02"), "0.556923076923");
        assert_eq!(rate_of(&conn, "GBP", "2026-12-01"), "105.46511627907");
        assert_eq!(rate_of(&conn, "JPY", "2026-12-01"), "");
    }

    #[test]
    fn bad_files_are_refused_plainly() {
        let conn = test_conn();
        for bad in [&b""[..], b"hello\nworld\n", b"date,amount\n2026-01-01,5\n"] {
            assert!(preview(&conn, bad, &RateImportOptions::default()).is_err());
        }
        let cross = RateImportOptions {
            layout: Some(RateLayout::Cross),
            ..Default::default()
        };
        let err = preview(&conn, RBI, &cross).unwrap_err().to_string();
        assert!(err.contains("INR column"), "{err}");
    }

    #[test]
    fn headings_are_read_as_currencies() {
        assert_eq!(heading_currency("USD"), Some(("USD".into(), 1)));
        assert_eq!(heading_currency(" usd/inr "), Some(("USD".into(), 1)));
        assert_eq!(heading_currency("JPY 100"), Some(("JPY".into(), 100)));
        assert_eq!(heading_currency("YEN"), Some(("JPY".into(), 100)));
        assert_eq!(heading_currency("Date"), None);
        assert_eq!(heading_currency(""), None);
        assert!(rate_cell("N/A", false).is_none());
        assert_eq!(rate_cell("83,20", true).unwrap().unwrap().as_str(), "83.2");
        assert!(rate_cell("abc", false).unwrap().is_err());
    }
}
