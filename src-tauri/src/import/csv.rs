//! CSV statements: separator and header detection, a column mapping (guessed from the header
//! names in several languages, saved per account), and one row per transaction.

use serde::{Deserialize, Serialize};

use super::text::{self, ALL_ORDERS, DateOrder};
use super::{Format, Parsed, RawRow, Sign, Skipped, parsed};
use crate::error::{AppError, AppResult};

/// Separators tried, in order of preference.
const DELIMITERS: [char; 4] = [',', ';', '\t', '|'];
/// Rows shown in the mapping step.
const SAMPLE_ROWS: usize = 5;

/// Which column holds what (0-based). A mapping needs a date and either an amount or a debit
/// and/or credit column.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CsvMapping {
    /// One of `,` `;` tab `|`; detected when missing.
    pub delimiter: Option<String>,
    /// The header row (0-based, counting every row of the file); detected when missing.
    pub header_row: Option<usize>,
    /// The file has no header row: data starts at `header_row`.
    pub no_header: bool,
    pub date: Option<usize>,
    /// One signed amount column.
    pub amount: Option<usize>,
    /// Money out (a positive number).
    pub debit: Option<usize>,
    /// Money in (a positive number).
    pub credit: Option<usize>,
    /// A `Dr`/`Cr` (or `S`/`H`, `Debit`/`Credit`) column that gives the amount's direction.
    pub direction: Option<usize>,
    pub payee: Option<usize>,
    pub notes: Option<usize>,
    pub reference: Option<usize>,
    pub currency: Option<usize>,
    /// The header names when the mapping was saved, to recognise the same layout next time.
    pub headers: Vec<String>,
}

impl CsvMapping {
    pub fn is_complete(&self) -> bool {
        self.date.is_some()
            && (self.amount.is_some() || self.debit.is_some() || self.credit.is_some())
    }

    fn columns(&self) -> impl Iterator<Item = usize> {
        [
            self.date,
            self.amount,
            self.debit,
            self.credit,
            self.direction,
            self.payee,
            self.notes,
            self.reference,
            self.currency,
        ]
        .into_iter()
        .flatten()
    }
}

/// Where the mapping in use came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MappingSource {
    Chosen,
    Saved,
    Guessed,
}

/// What the mapping step shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CsvInfo {
    pub delimiter: String,
    pub header_row: usize,
    pub has_header: bool,
    pub columns: usize,
    pub headers: Vec<String>,
    pub sample: Vec<Vec<String>>,
    pub mapping: CsvMapping,
    pub mapping_source: MappingSource,
}

fn reader(text: &str, delimiter: char) -> ::csv::Reader<&[u8]> {
    ::csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter as u8)
        .from_reader(text.as_bytes())
}

/// Every record with its line number. Fails only on text the CSV reader cannot handle at all.
fn records(text: &str, delimiter: char) -> AppResult<Vec<(usize, Vec<String>)>> {
    let mut out = Vec::new();
    for record in reader(text, delimiter).records() {
        let record =
            record.map_err(|e| AppError::Invalid(format!("the CSV file is damaged: {e}")))?;
        let line = record
            .position()
            .map_or(out.len() + 1, |p| p.line() as usize);
        out.push((line, record.iter().map(|c| c.trim().to_string()).collect()));
        if out.len() > super::MAX_ROWS + 1000 {
            return Err(AppError::Invalid(format!(
                "the file has more than {} rows; split it into smaller statements",
                super::MAX_ROWS
            )));
        }
    }
    Ok(out)
}

/// The most common field count (of rows with at least two fields) and how many rows have it.
fn mode_width(rows: &[(usize, Vec<String>)]) -> (usize, usize) {
    let mut counts = std::collections::BTreeMap::<usize, usize>::new();
    for (_, r) in rows {
        let width = r.len();
        if width >= 2 {
            *counts.entry(width).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|&(width, n)| (n, width))
        .unwrap_or((1, 0))
}

/// The separator that splits the first rows most consistently into two or more fields.
pub fn detect_delimiter(text: &str) -> char {
    let head: String = text.lines().take(40).collect::<Vec<_>>().join("\n");
    DELIMITERS
        .iter()
        .copied()
        .enumerate()
        .map(|(index, d)| {
            let rows: Vec<(usize, Vec<String>)> = reader(&head, d)
                .records()
                .filter_map(Result::ok)
                .map(|r| (0, r.iter().map(str::to_string).collect()))
                .collect();
            let (width, n) = mode_width(&rows);
            (d, n, width, std::cmp::Reverse(index))
        })
        .filter(|&(_, n, width, _)| n > 0 && width >= 2)
        // Most consistent first; then more columns; then the earlier separator.
        .max_by_key(|&(_, n, width, index)| (n, width, index))
        .map_or(',', |(d, _, _, _)| d)
}

fn looks_like_date(cell: &str) -> bool {
    ALL_ORDERS
        .iter()
        .any(|&o| text::parse_date(cell, o).is_some())
}

// ------------------------------------------------------------------------ header guessing

/// Header words for each field, most specific first. Lower case; matched as substrings unless
/// marked exact.
const DATE: &[&str] = &[
    "transaction date",
    "txn date",
    "tran date",
    "trans date",
    "posting date",
    "posted date",
    "booking date",
    "buchungstag",
    "buchungsdatum",
    "date opération",
    "date d'opération",
    "fecha operación",
    "fecha",
    "data operazione",
    "datum",
    "date",
    "data",
];
const VALUE_DATE: &[&str] = &["value", "valuta", "valeur", "wertstellung"];
const AMOUNT: &[&str] = &[
    "amount", "betrag", "montant", "importe", "importo", "bedrag", "umsatz", "valor",
];
const DEBIT: &[&str] = &[
    "debit",
    "withdrawal",
    "paid out",
    "money out",
    "dr amount",
    "soll",
    "débit",
    "cargo",
    "uscite",
    "afschrijving",
    "outflow",
    "spent",
];
const CREDIT: &[&str] = &[
    "credit",
    "deposit",
    "paid in",
    "money in",
    "cr amount",
    "haben",
    "crédit",
    "abono",
    "entrate",
    "bijschrijving",
    "inflow",
    "received",
];
const DIRECTION_EXACT: &[&str] = &[
    "dr/cr",
    "cr/dr",
    "dr / cr",
    "d/c",
    "c/d",
    "debit/credit",
    "credit/debit",
    "s/h",
    "soll/haben",
    "cd",
    "dc",
    "type dr/cr",
];
const REFERENCE: &[&str] = &[
    "chq./ref.no.",
    "ref no",
    "ref. no",
    "reference",
    "ref.",
    "transaction id",
    "txn id",
    "referenz",
    "référence",
    "referencia",
    "riferimento",
    "kenmerk",
    "utr",
    "ref",
];
const CURRENCY: &[&str] = &["currency", "ccy", "währung", "devise", "moneda", "divisa"];
const PAYEE: &[&str] = &[
    "payee",
    "beneficiary",
    "merchant",
    "counterparty",
    "counter party",
    "name",
    "empfänger",
    "auftraggeber",
    "begünstigter",
    "zahlungspflichtiger",
    "bénéficiaire",
    "beneficiario",
    "tegenpartij",
    "description",
    "narration",
    "particulars",
    "details",
    "libellé",
    "libelle",
    "concepto",
    "descrizione",
    "omschrijving",
];
const NOTES: &[&str] = &[
    "memo",
    "notes",
    "note",
    "remarks",
    "verwendungszweck",
    "purpose",
    "communication",
    "mitteilung",
    "comment",
    "description",
    "narration",
    "details",
    "libellé",
];
const NEVER_AMOUNT: &[&str] = &["balance", "saldo", "solde", "kontostand"];

fn find(
    headers: &[String],
    used: &mut Vec<usize>,
    words: &[&str],
    avoid: &[&str],
) -> Option<usize> {
    for word in words {
        for (i, h) in headers.iter().enumerate() {
            if used.contains(&i) || avoid.iter().any(|a| h.contains(a)) {
                continue;
            }
            if h.contains(word) {
                used.push(i);
                return Some(i);
            }
        }
    }
    None
}

/// Guess a mapping from header names (lower-cased).
pub fn guess(headers: &[String]) -> CsvMapping {
    let lower: Vec<String> = headers.iter().map(|h| h.trim().to_lowercase()).collect();
    let mut used = Vec::new();
    let mut m = CsvMapping {
        date: find(&lower, &mut used, DATE, VALUE_DATE)
            .or_else(|| find(&lower, &mut used, DATE, &[])),
        ..Default::default()
    };
    m.direction = lower
        .iter()
        .position(|h| DIRECTION_EXACT.contains(&h.as_str()))
        .filter(|i| !used.contains(i));
    if let Some(i) = m.direction {
        used.push(i);
    }
    m.debit = find(&lower, &mut used, DEBIT, NEVER_AMOUNT);
    m.credit = find(&lower, &mut used, CREDIT, NEVER_AMOUNT);
    if m.debit.is_none() || m.credit.is_none() {
        // One column of each is needed; a lone "credit" header may be a card number column.
        for side in [m.debit.take(), m.credit.take()].into_iter().flatten() {
            used.retain(|&u| u != side);
        }
        m.amount = find(&lower, &mut used, AMOUNT, NEVER_AMOUNT);
    }
    m.reference = find(&lower, &mut used, REFERENCE, &[]);
    m.currency = find(&lower, &mut used, CURRENCY, &[]);
    m.payee = find(&lower, &mut used, PAYEE, &[]);
    m.notes = find(&lower, &mut used, NOTES, &[]);
    m
}

/// Read a `Dr`/`Cr` style direction cell.
fn direction(cell: &str) -> Sign {
    let c = cell.trim().to_lowercase();
    if c.starts_with("dr")
        || c.starts_with("debit")
        || c.starts_with("db")
        || c == "d"
        || c == "s"
        || c.starts_with("soll")
        || c == "-"
        || c.starts_with("withdrawal")
    {
        Sign::Out
    } else if c.starts_with("cr")
        || c.starts_with("credit")
        || c == "c"
        || c == "h"
        || c.starts_with("haben")
        || c == "+"
        || c.starts_with("deposit")
    {
        Sign::In
    } else {
        Sign::AsWritten
    }
}

/// An empty cell, or one that is only zero (`0`, `0.00`, `-`), counts as no amount.
fn no_amount(cell: &str) -> bool {
    let digits: String = cell.chars().filter(char::is_ascii_digit).collect();
    digits.chars().all(|c| c == '0')
}

pub fn parse(
    text_in: &str,
    chosen: Option<&CsvMapping>,
    saved: Option<&CsvMapping>,
) -> AppResult<Parsed> {
    let delimiter = chosen
        .and_then(|m| m.delimiter.as_deref())
        .and_then(|d| d.chars().next())
        .filter(|d| DELIMITERS.contains(d))
        .unwrap_or_else(|| detect_delimiter(text_in));
    let all = records(text_in, delimiter)?;
    let (width, _) = mode_width(&all);

    let header_row = match chosen.and_then(|m| m.header_row) {
        Some(row) if row < all.len() => row,
        Some(_) => {
            return Err(AppError::Invalid(
                "the header row is past the end of the file".into(),
            ));
        }
        None => all.iter().position(|(_, r)| r.len() == width).unwrap_or(0),
    };
    let first = all
        .get(header_row)
        .map(|(_, r)| r.clone())
        .unwrap_or_default();
    let has_header = match chosen {
        Some(m) if m.header_row.is_some() => !m.no_header,
        _ => !first.iter().any(|c| looks_like_date(c)),
    };
    let columns = width.max(first.len());
    let headers: Vec<String> = if has_header {
        (0..columns)
            .map(|i| first.get(i).cloned().unwrap_or_default())
            .collect()
    } else {
        (1..=columns).map(|i| format!("Column {i}")).collect()
    };
    let data_start = if has_header {
        header_row + 1
    } else {
        header_row
    };

    let (mut mapping, source) = match (chosen, saved) {
        (Some(m), _) if m.is_complete() => (m.clone(), MappingSource::Chosen),
        (_, Some(s)) if has_header && s.is_complete() && s.headers == headers => {
            (s.clone(), MappingSource::Saved)
        }
        _ => (
            if has_header {
                guess(&headers)
            } else {
                CsvMapping::default()
            },
            MappingSource::Guessed,
        ),
    };
    mapping.delimiter = Some(delimiter.to_string());
    mapping.header_row = Some(header_row);
    mapping.no_header = !has_header;
    mapping.headers = if has_header {
        headers.clone()
    } else {
        Vec::new()
    };
    if mapping.columns().any(|c| c >= columns) {
        return Err(AppError::Invalid(
            "the column mapping does not fit this file; choose the columns again".into(),
        ));
    }

    let mut out = parsed(Format::Csv, DateOrder::Dmy);
    let data = all.get(data_start..).unwrap_or_default();
    out.csv = Some(CsvInfo {
        delimiter: delimiter.to_string(),
        header_row,
        has_header,
        columns,
        headers,
        sample: data
            .iter()
            .take(SAMPLE_ROWS)
            .map(|(_, r)| r.clone())
            .collect(),
        mapping: mapping.clone(),
        mapping_source: source,
    });
    if !mapping.is_complete() {
        return Ok(out);
    }
    let cell = |r: &[String], col: Option<usize>| -> String {
        col.and_then(|c| r.get(c)).cloned().unwrap_or_default()
    };
    for (line, record) in data {
        if record.iter().all(String::is_empty) {
            continue;
        }
        let mut row = RawRow::new(*line);
        row.date = cell(record, mapping.date);
        if row.date.is_empty() {
            out.skipped.push(Skipped {
                line: *line,
                reason: "no date".into(),
            });
            continue;
        }
        if mapping.amount.is_some() {
            row.amount = cell(record, mapping.amount);
            if mapping.direction.is_some() {
                row.sign = direction(&cell(record, mapping.direction));
            }
        } else {
            let debit = cell(record, mapping.debit);
            let credit = cell(record, mapping.credit);
            match (no_amount(&debit), no_amount(&credit)) {
                (false, false) => {
                    out.skipped.push(Skipped {
                        line: *line,
                        reason: "the row has both a debit and a credit".into(),
                    });
                    continue;
                }
                (false, true) => {
                    row.amount = debit;
                    row.sign = Sign::Out;
                }
                (true, false) => {
                    row.amount = credit;
                    row.sign = Sign::In;
                }
                (true, true) => {
                    out.skipped.push(Skipped {
                        line: *line,
                        reason: "no amount".into(),
                    });
                    continue;
                }
            }
        }
        let payee = cell(record, mapping.payee);
        row.payee = (!payee.is_empty()).then_some(payee);
        if mapping.notes != mapping.payee {
            row.notes = cell(record, mapping.notes);
        }
        let reference = cell(record, mapping.reference);
        row.reference = (!reference.is_empty()).then_some(reference);
        let currency = cell(record, mapping.currency);
        row.currency = (!currency.is_empty()).then_some(currency);
        out.rows.push(row);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimiter_detection() {
        assert_eq!(detect_delimiter("a,b,c\n1,2,3\n"), ',');
        assert_eq!(
            detect_delimiter("Datum;Betrag;Text\n01.02.2026;-12,50;Bäcker\n"),
            ';'
        );
        assert_eq!(detect_delimiter("a\tb\n1\t2\n"), '\t');
        assert_eq!(detect_delimiter("a|b|c\n1|2|3\n"), '|');
    }

    #[test]
    fn guesses_english_indian_german_and_french_headers() {
        let h = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // HDFC-style Indian statement.
        let m = guess(&h(&[
            "Date",
            "Narration",
            "Chq./Ref.No.",
            "Value Dt",
            "Withdrawal Amt.",
            "Deposit Amt.",
            "Closing Balance",
        ]));
        assert_eq!(m.date, Some(0));
        assert_eq!(m.payee, Some(1));
        assert_eq!(m.reference, Some(2));
        assert_eq!(m.debit, Some(4));
        assert_eq!(m.credit, Some(5));
        assert_eq!(m.amount, None);

        let m = guess(&h(&[
            "Buchungstag",
            "Valuta",
            "Auftraggeber/Empfänger",
            "Verwendungszweck",
            "Betrag",
            "Währung",
        ]));
        assert_eq!(m.date, Some(0));
        assert_eq!(m.payee, Some(2));
        assert_eq!(m.notes, Some(3));
        assert_eq!(m.amount, Some(4));
        assert_eq!(m.currency, Some(5));

        let m = guess(&h(&["Date opération", "Libellé", "Montant", "Solde"]));
        assert_eq!((m.date, m.payee, m.amount), (Some(0), Some(1), Some(2)));

        let m = guess(&h(&[
            "Txn Date",
            "Description",
            "Amount",
            "Dr/Cr",
            "Balance",
        ]));
        assert_eq!((m.amount, m.direction), (Some(2), Some(3)));
    }

    #[test]
    fn preamble_lines_are_skipped_and_debit_credit_columns_read() {
        let text = "Statement for account 1234\nFrom 01/01/2026 to 31/01/2026\n\
                    Date,Narration,Ref,Withdrawal,Deposit,Balance\n\
                    05/01/2026,UPI-SWIGGY,111,450.00,,9550.00\n\
                    06/01/2026,SALARY,112,,\"1,00,000.00\",109550.00\n\
                    ,Opening balance,,,,10000.00\n\
                    07/01/2026,BOTH,113,1.00,2.00,0\n";
        let p = parse(text, None, None).unwrap();
        let info = p.csv.as_ref().unwrap();
        assert_eq!(info.header_row, 2);
        assert!(info.has_header);
        assert_eq!(info.mapping_source, MappingSource::Guessed);
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.rows[0].amount, "450.00");
        assert_eq!(p.rows[0].sign, Sign::Out);
        assert_eq!(p.rows[0].payee.as_deref(), Some("UPI-SWIGGY"));
        assert_eq!(p.rows[0].reference.as_deref(), Some("111"));
        assert_eq!(p.rows[1].amount, "1,00,000.00");
        assert_eq!(p.rows[1].sign, Sign::In);
        assert_eq!(
            p.skipped
                .iter()
                .map(|s| (s.line, s.reason.as_str()))
                .collect::<Vec<_>>(),
            vec![(6, "no date"), (7, "the row has both a debit and a credit")]
        );
    }

    #[test]
    fn saved_mapping_is_used_only_for_the_same_layout() {
        let text = "When,Who,How much\n2026-01-02,Shop,-5.00\n";
        let p = parse(text, None, None).unwrap();
        assert!(p.rows.is_empty(), "nothing guessed for unknown headers");
        let mut chosen = p.csv.unwrap().mapping;
        chosen.date = Some(0);
        chosen.payee = Some(1);
        chosen.amount = Some(2);
        let p = parse(text, Some(&chosen), None).unwrap();
        assert_eq!(p.rows.len(), 1);
        let saved = p.csv.unwrap().mapping;
        assert_eq!(saved.headers, vec!["When", "Who", "How much"]);
        let again = parse(text, None, Some(&saved)).unwrap();
        assert_eq!(again.csv.unwrap().mapping_source, MappingSource::Saved);
        assert_eq!(again.rows.len(), 1);
        let other = parse("A,B,C\n2026-01-02,x,1\n", None, Some(&saved)).unwrap();
        assert_eq!(other.csv.unwrap().mapping_source, MappingSource::Guessed);
    }

    #[test]
    fn headerless_files_and_direction_columns() {
        let p = parse(
            "01/02/2026,Shop,12.00,DR\n02/02/2026,Pay,100.00,CR\n",
            None,
            None,
        )
        .unwrap();
        let info = p.csv.unwrap();
        assert!(!info.has_header);
        assert_eq!(info.headers[0], "Column 1");
        let m = CsvMapping {
            date: Some(0),
            payee: Some(1),
            amount: Some(2),
            direction: Some(3),
            ..info.mapping
        };
        let p = parse(
            "01/02/2026,Shop,12.00,DR\n02/02/2026,Pay,100.00,CR\n",
            Some(&m),
            None,
        )
        .unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.rows[0].sign, Sign::Out);
        assert_eq!(p.rows[1].sign, Sign::In);
    }

    #[test]
    fn a_mapping_past_the_last_column_is_refused() {
        let m = CsvMapping {
            date: Some(0),
            amount: Some(9),
            ..Default::default()
        };
        assert!(parse("a,b\n1,2\n", Some(&m), None).is_err());
    }
}
