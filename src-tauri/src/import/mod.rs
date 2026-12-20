//! Statement import (Phase 5): CSV, OFX/QFX, QIF, CAMT.053 and MT940.
//!
//! A file goes through three pure steps and one database step:
//! 1. [`parse`]: bytes → text ([`text::decode`]) → the format's rows, amounts and dates still
//!    as written ([`RawRow`]). Lines that are not transactions are reported in `skipped`.
//! 2. [`normalize`]: dates and amounts are read with the chosen (or detected) date order and
//!    decimal separator, into [`Line`]s in the account's currency.
//! 3. [`ledger::preview`]: each line is matched against the account (duplicates), and
//!    [`ledger::commit`] saves the chosen lines as one import batch that can be undone.
//!
//! Nothing here touches the network. Amounts become integer minor units through
//! [`text::parse_amount`]; floats are never used.

pub mod camt;
pub mod csv;
pub mod ledger;
pub mod mt940;
pub mod ofx;
pub mod qif;
pub mod rates;
pub mod text;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::models::ClearedState;
use crate::money::Money;
pub use text::{DateOrder, DecimalSep, Encoding};

/// Largest statement file read (20 MiB).
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
/// Most transactions in one import.
pub const MAX_ROWS: usize = 100_000;
/// Longest payee name kept (the `payees` table allows 200 characters).
const MAX_PAYEE: usize = 200;
/// Longest note kept (the `transactions` table allows 2000 characters).
const MAX_NOTES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    /// OFX 1.x (SGML) and 2.x (XML); QFX is OFX with Quicken's extra tags.
    Ofx,
    Qif,
    /// ISO 20022 bank-to-customer statement (CAMT.053), common in Europe (SEPA).
    Camt053,
    /// SWIFT MT940 customer statement.
    Mt940,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Ofx => "ofx",
            Self::Qif => "qif",
            Self::Camt053 => "camt053",
            Self::Mt940 => "mt940",
        }
    }

    /// Recognise a format from the start of the file, then from the file name.
    pub fn detect(text: &str, file_name: &str) -> Format {
        let head: String = text.chars().take(4096).collect();
        let upper = head.to_uppercase();
        let start = head.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
        if upper.contains("OFXHEADER") || upper.contains("<OFX>") {
            return Self::Ofx;
        }
        let starts = |prefix: &str| {
            start
                .get(..prefix.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(prefix))
        };
        if starts("!type") || starts("!account") || starts("!option") {
            return Self::Qif;
        }
        if head.contains("BkToCstmrStmt") || head.contains("camt.053") {
            return Self::Camt053;
        }
        if (start.starts_with("{1:") || start.starts_with(":20:")) && head.contains(":61:")
            || head.contains("\n:20:") && head.contains(":60F:")
        {
            return Self::Mt940;
        }
        let lower = file_name.to_lowercase();
        let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
        match ext {
            "ofx" | "qfx" => Self::Ofx,
            "qif" => Self::Qif,
            "sta" | "mt940" | "940" => Self::Mt940,
            "xml" => Self::Camt053,
            _ => Self::Csv,
        }
    }
}

/// How a row's amount carries its sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// The text carries the sign (`-12.00`, `12.00 Dr`).
    AsWritten,
    /// Money out whatever the text says (a debit column, `DBIT`, MT940 `D`).
    Out,
    /// Money in whatever the text says.
    In,
}

/// One transaction as the file writes it.
#[derive(Debug, Clone, PartialEq)]
pub struct RawRow {
    /// Line (CSV, QIF, MT940) or entry (OFX, CAMT) number in the file, from 1.
    pub line: usize,
    pub date: String,
    pub amount: String,
    pub sign: Sign,
    pub payee: Option<String>,
    pub notes: String,
    /// The bank's own id for the row, when the file has one.
    pub reference: Option<String>,
    /// The row's own currency, when the file states one per row.
    pub currency: Option<String>,
    pub cleared: ClearedState,
    /// A category name from the file (`Group: Category` or just `Category`).
    pub category: Option<String>,
    /// Tag names from the file.
    pub tags: Vec<String>,
    /// The account the file says the row belongs to (a Cuneva export lists every account).
    pub account: Option<String>,
}

impl RawRow {
    pub fn new(line: usize) -> Self {
        Self {
            line,
            date: String::new(),
            amount: String::new(),
            sign: Sign::AsWritten,
            payee: None,
            notes: String::new(),
            reference: None,
            currency: None,
            cleared: ClearedState::Cleared,
            category: None,
            tags: Vec::new(),
            account: None,
        }
    }
}

/// A line of the file that is not imported, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skipped {
    pub line: usize,
    pub reason: String,
}

/// The result of [`parse`].
#[derive(Debug, Clone)]
pub struct Parsed {
    pub format: Format,
    pub encoding: Encoding,
    pub rows: Vec<RawRow>,
    pub skipped: Vec<Skipped>,
    pub warnings: Vec<String>,
    /// The statement currency the file states, if any.
    pub currency: Option<String>,
    /// Set when the format fixes the decimal separator (OFX, CAMT, MT940).
    pub decimal: Option<DecimalSep>,
    /// The date order to try first when dates are ambiguous.
    pub preferred_order: DateOrder,
    pub csv: Option<csv::CsvInfo>,
}

/// Choices from the import wizard. Anything left out is detected.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ImportOptions {
    pub format: Option<Format>,
    pub date_order: Option<DateOrder>,
    pub decimal: Option<DecimalSep>,
    pub csv: Option<csv::CsvMapping>,
    /// Flip every sign: for card statements that list spending as positive numbers.
    pub invert: bool,
}

/// Parse a statement file. `saved` is the CSV mapping last used for the account, applied when
/// the file's columns match it and the wizard gave none.
pub fn parse(
    bytes: &[u8],
    file_name: &str,
    options: &ImportOptions,
    saved: Option<&csv::CsvMapping>,
) -> AppResult<Parsed> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(AppError::Invalid(
            "the file is larger than 20 MB; split it into smaller statements".into(),
        ));
    }
    let (text, encoding) = text::decode(bytes);
    if text.trim().is_empty() {
        return Err(AppError::Invalid("the file is empty".into()));
    }
    let format = options
        .format
        .unwrap_or_else(|| Format::detect(&text, file_name));
    let mut parsed = match format {
        Format::Csv => csv::parse(&text, options.csv.as_ref(), saved)?,
        Format::Ofx => ofx::parse(&text)?,
        Format::Qif => qif::parse(&text)?,
        Format::Camt053 => camt::parse(&text)?,
        Format::Mt940 => mt940::parse(&text)?,
    };
    parsed.encoding = encoding;
    if parsed.rows.len() > MAX_ROWS {
        return Err(AppError::Invalid(format!(
            "the file has more than {MAX_ROWS} transactions; split it into smaller statements"
        )));
    }
    if parsed.rows.is_empty() && parsed.csv.is_none() {
        return Err(AppError::Invalid(format!(
            "no transactions were found in this {} file",
            format.as_str().to_uppercase()
        )));
    }
    Ok(parsed)
}

/// An empty [`Parsed`] for a format, filled in by the format's parser.
pub(crate) fn parsed(format: Format, preferred_order: DateOrder) -> Parsed {
    Parsed {
        format,
        encoding: Encoding::Utf8,
        rows: Vec::new(),
        skipped: Vec::new(),
        warnings: Vec::new(),
        currency: None,
        decimal: None,
        preferred_order,
        csv: None,
    }
}

/// One transaction ready for the ledger.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub line: usize,
    pub date: String,
    pub amount: Money,
    pub payee: Option<String>,
    pub notes: String,
    pub reference: Option<String>,
    /// The row's currency when it differs from the account's: the row is not imported.
    pub other_currency: Option<String>,
    pub cleared: ClearedState,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub account: Option<String>,
}

/// The result of [`normalize`].
#[derive(Debug, Clone)]
pub struct Normalized {
    pub date_order: DateOrder,
    /// Every order that reads all the dates (more than one means the dates are ambiguous).
    pub date_orders: Vec<DateOrder>,
    pub decimal: DecimalSep,
    pub lines: Vec<Line>,
    pub skipped: Vec<Skipped>,
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// A name from the file (category, tag, account), squashed; `None` when empty.
fn name(text: Option<&str>) -> Option<String> {
    text.map(text::squash)
        .filter(|t| !t.is_empty())
        .map(|t| clip(&t, MAX_PAYEE))
}

/// Read dates and amounts. `currency` and `decimals` are the account's.
pub fn normalize(
    parsed: &Parsed,
    options: &ImportOptions,
    currency: &str,
    decimals: u8,
) -> Normalized {
    let date_orders = text::detect_order(
        parsed.rows.iter().map(|r| r.date.as_str()),
        parsed.preferred_order,
    );
    let date_order = options.date_order.unwrap_or(date_orders[0]);
    let decimal = options
        .decimal
        .or(parsed.decimal)
        .unwrap_or_else(|| text::detect_decimal(parsed.rows.iter().map(|r| r.amount.as_str())).0);
    let mut lines = Vec::with_capacity(parsed.rows.len());
    let mut skipped = parsed.skipped.clone();
    for row in &parsed.rows {
        let Some(date) = text::parse_date(&row.date, date_order) else {
            skipped.push(Skipped {
                line: row.line,
                reason: if row.date.trim().is_empty() {
                    "no date".into()
                } else {
                    format!("“{}” is not a date in the chosen order", row.date.trim())
                },
            });
            continue;
        };
        let amount = match text::parse_amount(&row.amount, decimal, decimals) {
            Ok(a) => a,
            Err(reason) => {
                skipped.push(Skipped {
                    line: row.line,
                    reason,
                });
                continue;
            }
        };
        let mut amount = match row.sign {
            Sign::AsWritten => amount,
            Sign::Out => amount.abs().neg(),
            Sign::In => amount.abs(),
        };
        if options.invert {
            amount = amount.neg();
        }
        if amount.is_zero() {
            skipped.push(Skipped {
                line: row.line,
                reason: "the amount is zero".into(),
            });
            continue;
        }
        let other_currency = row
            .currency
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case(currency))
            .map(str::to_uppercase);
        let payee = row
            .payee
            .as_deref()
            .map(text::squash)
            .filter(|p| !p.is_empty())
            .map(|p| clip(&p, MAX_PAYEE));
        lines.push(Line {
            line: row.line,
            date,
            amount,
            payee,
            notes: clip(&text::squash(&row.notes), MAX_NOTES),
            reference: row
                .reference
                .as_deref()
                .map(str::trim)
                .filter(|r| !r.is_empty())
                .map(str::to_string),
            other_currency,
            cleared: row.cleared,
            category: name(row.category.as_deref()),
            tags: row.tags.iter().filter_map(|t| name(Some(t))).collect(),
            account: name(row.account.as_deref()),
        });
    }
    skipped.sort_by_key(|s| s.line);
    Normalized {
        date_order,
        date_orders,
        decimal,
        lines,
        skipped,
    }
}

#[cfg(test)]
mod fixture_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_are_recognised() {
        assert_eq!(
            Format::detect("OFXHEADER:100\nDATA:OFXSGML", "x.txt"),
            Format::Ofx
        );
        assert_eq!(
            Format::detect("<?xml version=\"1.0\"?><?OFX OFXHEADER=\"200\"?><OFX>", "a"),
            Format::Ofx
        );
        assert_eq!(Format::detect("!Type:Bank\nD1/2/26\n^", "a"), Format::Qif);
        assert_eq!(
            Format::detect(
                "<?xml version=\"1.0\"?><Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:camt.053.001.02\"><BkToCstmrStmt>",
                "a"
            ),
            Format::Camt053
        );
        assert_eq!(
            Format::detect(
                ":20:STMT\n:25:123\n:28C:1\n:60F:C260101EUR0,00\n:61:2601",
                "a"
            ),
            Format::Mt940
        );
        assert_eq!(Format::detect("Date,Amount\n", "a.csv"), Format::Csv);
        assert_eq!(Format::detect("anything", "statement.QFX"), Format::Ofx);
    }

    #[test]
    fn normalize_applies_signs_currency_and_inversion() {
        let mut p = parsed(Format::Csv, DateOrder::Dmy);
        let mut a = RawRow::new(2);
        a.date = "31/01/2026".into();
        a.amount = "1,234.50".into();
        a.sign = Sign::Out;
        let mut b = RawRow::new(3);
        b.date = "01/02/2026".into();
        b.amount = "-10.00".into();
        b.sign = Sign::In;
        b.currency = Some("usd".into());
        let mut c = RawRow::new(4);
        c.date = "nope".into();
        c.amount = "1".into();
        let mut d = RawRow::new(5);
        d.date = "02/02/2026".into();
        d.amount = "0.00".into();
        p.rows = vec![a, b, c, d];
        let n = normalize(&p, &ImportOptions::default(), "INR", 2);
        assert_eq!(n.date_order, DateOrder::Dmy);
        assert_eq!(n.lines.len(), 2);
        assert_eq!(n.lines[0].amount.minor(), -123_450);
        assert_eq!(n.lines[0].date, "2026-01-31");
        assert_eq!(n.lines[1].amount.minor(), 1_000);
        assert_eq!(n.lines[1].other_currency.as_deref(), Some("USD"));
        assert_eq!(
            n.skipped.iter().map(|s| s.line).collect::<Vec<_>>(),
            vec![4, 5]
        );
        let inverted = normalize(
            &p,
            &ImportOptions {
                invert: true,
                ..Default::default()
            },
            "INR",
            2,
        );
        assert_eq!(inverted.lines[0].amount.minor(), 123_450);
    }
}
