//! SWIFT MT940 customer statements. Each `:61:` statement line is a transaction; the `:86:`
//! that follows it carries the details, either as free text, in the German structured form
//! (`?20`–`?29` purpose, `?32`/`?33` name) or in the `/NAME/…/REMI/…` form used by Dutch and
//! other banks.

use std::collections::BTreeSet;

use super::text::{DateOrder, DecimalSep, squash, ymd};
use super::{Format, Parsed, RawRow, Sign, Skipped, parsed};
use crate::error::{AppError, AppResult};

/// A `:tag:` field and its text (continuation lines joined with `\n`).
struct Field {
    tag: String,
    line: usize,
    text: String,
}

fn tag_of(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix(':')?;
    let end = rest.find(':')?;
    let tag = &rest[..end];
    let valid = (2..=3).contains(&tag.len())
        && tag[..2].bytes().all(|b| b.is_ascii_digit())
        && tag[2..].bytes().all(|b| b.is_ascii_uppercase());
    valid.then(|| (tag, &rest[end + 1..]))
}

fn fields(text: &str) -> Vec<Field> {
    let mut out: Vec<Field> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let mut line = raw.trim_end_matches('\r');
        // SWIFT envelope: `{1:…}{2:…}{4:` before the fields and `-}` after them.
        while line.starts_with('{') {
            match line.find('}') {
                Some(end) if !line[..end].ends_with("{4:") && !line.starts_with("{4:") => {
                    line = &line[end + 1..];
                }
                _ => {
                    line = line.strip_prefix("{4:").unwrap_or(line);
                    break;
                }
            }
        }
        if line.trim() == "-}" || line.trim() == "-" || line.trim().is_empty() {
            continue;
        }
        if let Some((tag, value)) = tag_of(line) {
            out.push(Field {
                tag: tag.to_string(),
                line: i + 1,
                text: value.to_string(),
            });
        } else if let Some(last) = out.last_mut() {
            last.text.push('\n');
            last.text.push_str(line);
        }
    }
    out
}

/// `YYMMDD` → ISO date.
fn short_date(text: &str) -> Option<String> {
    if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let yy: i32 = text[..2].parse().ok()?;
    let year = if yy >= 70 { 1900 + yy } else { 2000 + yy };
    ymd(year, text[2..4].parse().ok()?, text[4..6].parse().ok()?)
}

/// A parsed `:61:` line.
#[derive(Debug, PartialEq)]
struct StatementLine {
    date: String,
    amount: String,
    sign: Sign,
    reference: Option<String>,
    supplementary: String,
}

fn statement_line(text: &str) -> Result<StatementLine, String> {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let s = first.trim();
    let bad = || format!("“{s}” is not an MT940 statement line");
    let date = s.get(..6).and_then(short_date).ok_or_else(bad)?;
    let mut pos = 6;
    // Optional entry date (MMDD).
    if s.get(pos..pos + 4)
        .is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))
    {
        pos += 4;
    }
    let (sign, mark_len) = if s[pos..].starts_with("RD") {
        (Sign::In, 2)
    } else if s[pos..].starts_with("RC") {
        (Sign::Out, 2)
    } else if s[pos..].starts_with('D') {
        (Sign::Out, 1)
    } else if s[pos..].starts_with('C') {
        (Sign::In, 1)
    } else {
        return Err(bad());
    };
    pos += mark_len;
    // Optional funds code: the third letter of the currency code.
    if s[pos..].starts_with(|c: char| c.is_ascii_alphabetic()) {
        pos += 1;
    }
    let amount_len = s[pos..]
        .find(|c: char| !(c.is_ascii_digit() || c == ','))
        .unwrap_or(s.len() - pos);
    let amount = s[pos..pos + amount_len].to_string();
    if amount.is_empty() {
        return Err(bad());
    }
    pos += amount_len;
    // Transaction type: one letter and three characters (NTRF, NMSC, F123 …).
    let after_type = s.get(pos + 4..).unwrap_or("");
    let (customer, bank) = match after_type.split_once("//") {
        Some((c, b)) => (c.trim(), b.trim()),
        None => (after_type.trim(), ""),
    };
    let usable = |r: &str| !r.is_empty() && !r.eq_ignore_ascii_case("NONREF");
    let reference = if usable(bank) {
        Some(format!("{date}/{bank}"))
    } else if usable(customer) {
        Some(format!("{date}/{customer}/{amount}"))
    } else {
        None
    };
    Ok(StatementLine {
        date,
        amount,
        sign,
        reference,
        supplementary: squash(rest),
    })
}

/// Keys of the `/KEY/value/` form of `:86:`.
const SLASH_KEYS: &[&str] = &[
    "TRTP",
    "IBAN",
    "BIC",
    "NAME",
    "REMI",
    "EREF",
    "MARF",
    "CSID",
    "ORDP",
    "BENM",
    "ID",
    "ADDR",
    "PREF",
    "RTRN",
    "ULTD",
    "ULTC",
    "ULTB",
    "PURP",
    "SVCL",
    "CDTRREFTP",
    "CDTRREF",
    "ISSR",
    "USTD",
    "STRD",
    "CD",
    "PREF",
];

/// Payee and notes from an `:86:` field.
fn details(info: &str) -> (Option<String>, String) {
    let joined: String = info.lines().collect();
    // German structured form: `166?00GUTSCHRIFT?20Text?21more?32Name?33rest`.
    if joined.contains("?20") || joined.contains("?32") || joined.contains("?00") {
        let mut purpose = Vec::new();
        let mut name = String::new();
        let mut posting = String::new();
        for part in joined.split('?').skip(1) {
            let (code, value) = part.split_at(part.len().min(2));
            match code {
                "00" => posting = value.to_string(),
                "20" | "21" | "22" | "23" | "24" | "25" | "26" | "27" | "28" | "29" | "60"
                | "61" | "62" | "63" => purpose.push(value.to_string()),
                "32" | "33" => name.push_str(value),
                _ => {}
            }
        }
        let mut notes = purpose.concat();
        if notes.is_empty() {
            notes = posting;
        }
        return (
            Some(squash(&name)).filter(|n| !n.is_empty()),
            squash(&notes),
        );
    }
    if joined.contains("/NAME/") || joined.contains("/REMI/") {
        let mut current: Option<&str> = None;
        let mut values: Vec<(&str, String)> = Vec::new();
        for part in joined.split('/') {
            if SLASH_KEYS.contains(&part) {
                current = Some(part);
                values.push((part, String::new()));
            } else if let (Some(_), Some(last)) = (current, values.last_mut()) {
                if !last.1.is_empty() {
                    last.1.push('/');
                }
                last.1.push_str(part);
            }
        }
        let get = |key: &str| {
            values
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| squash(v.trim_matches('/')))
                .unwrap_or_default()
        };
        let mut notes = get("REMI");
        // `/REMI/USTD//text/` keeps the text after the inner key.
        if notes.is_empty() {
            notes = get("USTD");
        }
        let payee = get("NAME");
        return (Some(payee).filter(|p| !p.is_empty()), notes);
    }
    (None, squash(info))
}

pub fn parse(text: &str) -> AppResult<Parsed> {
    let fields = fields(text);
    if !fields.iter().any(|f| f.tag == "61") {
        return Err(AppError::Invalid(
            "this does not look like an MT940 statement (no :61: lines)".into(),
        ));
    }
    let mut out = parsed(Format::Mt940, DateOrder::Ymd);
    out.decimal = Some(DecimalSep::Comma);
    let mut currencies = BTreeSet::new();
    let mut accounts = BTreeSet::new();
    // Whether the last row may still take an :86: (only the one straight after its :61:).
    let mut open = false;
    for field in &fields {
        match field.tag.as_str() {
            "25" => {
                accounts.insert(field.text.trim().to_string());
            }
            "60F" | "60M" => {
                // C/D mark, YYMMDD, currency, amount.
                if let Some(currency) = field.text.trim().get(7..10) {
                    currencies.insert(currency.to_uppercase());
                }
                open = false;
            }
            "61" => match statement_line(&field.text) {
                Ok(line) => {
                    let mut row = RawRow::new(field.line);
                    row.date = line.date;
                    row.amount = line.amount;
                    row.sign = line.sign;
                    row.reference = line.reference;
                    row.notes = line.supplementary;
                    out.rows.push(row);
                    open = true;
                }
                Err(reason) => {
                    out.skipped.push(Skipped {
                        line: field.line,
                        reason,
                    });
                    open = false;
                }
            },
            "86" if open => {
                if let Some(row) = out.rows.last_mut() {
                    let (payee, notes) = details(&field.text);
                    row.payee = payee;
                    if !notes.is_empty() {
                        row.notes = squash(&format!("{notes} {}", row.notes));
                    }
                }
                open = false;
            }
            _ => open = false,
        }
    }
    if currencies.len() > 1 {
        out.warnings.push(format!(
            "the file has statements in several currencies ({}); import each into its own account",
            currencies.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    out.currency = currencies.into_iter().next();
    if accounts.len() > 1 {
        out.warnings.push(format!(
            "the file has {} accounts; all of their transactions go into the account you chose",
            accounts.len()
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statement_lines() {
        let l = statement_line("2601150115D1234,56NTRFNONREF//B-1\nextra info").unwrap();
        assert_eq!(l.date, "2026-01-15");
        assert_eq!((l.amount.as_str(), l.sign), ("1234,56", Sign::Out));
        assert_eq!(l.reference.as_deref(), Some("2026-01-15/B-1"));
        assert_eq!(l.supplementary, "extra info");
        let l = statement_line("260116CR500,NMSCINV-7").unwrap();
        assert_eq!(
            (l.amount.as_str(), l.sign),
            ("500,", Sign::In),
            "funds code R skipped"
        );
        assert_eq!(l.reference.as_deref(), Some("2026-01-16/INV-7/500,"));
        let l = statement_line("260117RD10,00NTRFNONREF").unwrap();
        assert_eq!(l.sign, Sign::In, "a reversed debit is money in");
        assert_eq!(l.reference, None);
        assert!(statement_line("26011X").is_err());
        assert!(statement_line("260230D1,00NTRF").is_err(), "no 30 February");
    }

    #[test]
    fn details_in_three_styles() {
        assert_eq!(
            details(
                "166?00GUTSCHRIFT?20Gehalt Januar?21 2026?30DEUTDEFF?31DE123\n?32Arbeitgeber AG?33Berlin"
            ),
            (
                Some("Arbeitgeber AGBerlin".into()),
                "Gehalt Januar 2026".into()
            )
        );
        assert_eq!(
            details(
                "/TRTP/SEPA OVERBOEKING/IBAN/NL91ABNA0417164300/BIC/ABNANL2A/NAME/J. de Vries/REMI/Factuur 12/2026/EREF/NOTPROVIDED"
            ),
            (Some("J. de Vries".into()), "Factuur 12/2026".into())
        );
        assert_eq!(
            details("CARD PAYMENT\nSUPERMARKET 42"),
            (None, "CARD PAYMENT SUPERMARKET 42".into())
        );
    }

    #[test]
    fn reads_a_statement_with_envelope() {
        let text = "{1:F01BANKDEFFAXXX0000000000}{2:O9401200260131BANKDEFFAXXX00000000002601311200N}{4:\r\n\
:20:STMT-1\r\n:25:DE89370400440532013000\r\n:28C:1/1\r\n:60F:C260101EUR1000,00\r\n\
:61:2601050105D12,50NTRFNONREF//B1\r\n:86:?00LASTSCHRIFT?20Strom Januar?32Stadtwerke\r\n\
:61:2601100110C2500,00NTRFNONREF//B2\r\n:86:/NAME/Employer BV/REMI/Salary\r\n\
:61:2601110111D1,00NTRF\r\n\
:61:BAD LINE\r\n:86:orphan details\r\n\
:62F:C260131EUR3486,50\r\n-}";
        let p = parse(text).unwrap();
        assert_eq!(p.currency.as_deref(), Some("EUR"));
        assert_eq!(p.decimal, Some(DecimalSep::Comma));
        assert_eq!(p.rows.len(), 3);
        assert_eq!(p.rows[0].payee.as_deref(), Some("Stadtwerke"));
        assert_eq!(p.rows[0].notes, "Strom Januar");
        assert_eq!(p.rows[1].payee.as_deref(), Some("Employer BV"));
        assert_eq!(p.rows[2].payee, None);
        assert_eq!(p.skipped.len(), 1);
        assert!(parse(":20:X\n:25:Y\n").is_err());
    }
}
