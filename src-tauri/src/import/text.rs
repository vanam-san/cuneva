//! Text handling shared by every statement format: decoding the file, and reading amounts and
//! dates written in the many styles banks use around the world.

use serde::{Deserialize, Serialize};

use crate::money::Money;

// ------------------------------------------------------------------------------ decoding

/// How the file's bytes were turned into text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    Utf8,
    Utf16le,
    Utf16be,
    /// Windows-1252, a superset of ISO-8859-1 (Latin-1), used when the file is not UTF-8.
    Windows1252,
}

/// The characters Windows-1252 puts at 0x80–0x9F (the rest of the high half is Latin-1).
/// Unused positions map to the C1 control of the same value, as Windows does.
const CP1252_HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

fn decode_utf16(bytes: &[u8], little: bool) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|&p| {
        if little {
            u16::from_le_bytes(p)
        } else {
            u16::from_be_bytes(p)
        }
    });
    char::decode_utf16(units)
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// Decode a statement file: UTF-8 (with or without a BOM), UTF-16 (by its BOM), otherwise
/// Windows-1252. Line endings are left as they are.
pub fn decode(bytes: &[u8]) -> (String, Encoding) {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return (String::from_utf8_lossy(rest).into_owned(), Encoding::Utf8);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return (decode_utf16(rest, true), Encoding::Utf16le);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return (decode_utf16(rest, false), Encoding::Utf16be);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_string(), Encoding::Utf8),
        Err(_) => (
            bytes
                .iter()
                .map(|&b| match b {
                    0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)],
                    _ => char::from(b),
                })
                .collect(),
            Encoding::Windows1252,
        ),
    }
}

/// Collapse runs of whitespace (including line breaks) to single spaces and trim.
pub fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ------------------------------------------------------------------------------- amounts

/// The character that separates whole units from the fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DecimalSep {
    /// `1,234.56`, `1,23,456.78`, `1'234.56`, `1 234.56`
    Dot,
    /// `1.234,56`, `1 234,56`
    Comma,
}

fn is_group_space(c: char) -> bool {
    // Space, no-break space, narrow no-break space, thin space.
    matches!(c, ' ' | '\u{A0}' | '\u{202F}' | '\u{2009}')
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’')
}

/// Split off a sign written around the number: `-1`, `1-`, `(1)`, `+1`, `−1`, `1 Dr`, `1 CR`.
/// Returns the remaining text and whether the amount is negative. A trailing `Dr`/`Db`/`Debit`
/// means money out and `Cr`/`Credit` money in, as on Indian and UK statements.
fn strip_sign(raw: &str) -> Result<(String, bool), String> {
    let mut s = raw.trim().to_string();
    let mut negative = false;
    let mut signs = 0;
    let lower = s.to_lowercase();
    for (suffix, neg) in [
        ("debit", true),
        ("credit", false),
        ("dr", true),
        ("db", true),
        ("cr", false),
    ] {
        if lower.ends_with(suffix) {
            let cut = s.len() - suffix.len();
            // Only a separate marker: "100 Dr", "100Dr", not part of a word.
            let before = s[..cut].trim_end();
            if before.ends_with(|c: char| c.is_ascii_digit() || c == '.' || c == ',' || c == ')') {
                s = before.to_string();
                negative = neg;
                signs += 1;
                break;
            }
        }
    }
    // Peel signs off until none is left, counting them: one is allowed.
    loop {
        let next = if s.len() >= 2 && s.starts_with('(') && s.ends_with(')') {
            Some((s[1..s.len() - 1].to_string(), true))
        } else if let Some(rest) = s.strip_prefix(['-', '−']) {
            Some((rest.to_string(), true))
        } else if let Some(rest) = s.strip_suffix(['-', '−']) {
            Some((rest.to_string(), true))
        } else {
            s.strip_prefix('+').map(|rest| (rest.to_string(), false))
        };
        let Some((rest, flips)) = next else { break };
        s = rest.trim().to_string();
        if flips {
            negative = !negative;
        }
        signs += 1;
        if signs > 2 {
            break;
        }
    }
    if signs > 1 {
        return Err(format!("“{raw}” has more than one sign"));
    }
    Ok((s, negative))
}

/// Remove a currency code or symbol before or after the number (`₹`, `EUR`, `CHF`, `$`).
fn strip_currency(s: &str) -> String {
    let core = s.trim_matches(|c: char| {
        !(c.is_ascii_digit() || c == '.' || c == ',' || is_group_space(c) || is_apostrophe(c))
    });
    core.trim().to_string()
}

/// Check digit grouping: groups after the first are 2 or 3 digits (Indian `1,23,456` or
/// `1,234,567`) and the last whole group is 3. This catches `1,5` read with the wrong
/// separator instead of silently turning it into 15.
fn grouping_ok(groups: &[&str]) -> bool {
    let Some((first, rest)) = groups.split_first() else {
        return false;
    };
    if first.is_empty() || first.len() > 3 {
        return false;
    }
    match rest.split_last() {
        None => true,
        Some((last, middle)) => {
            last.len() == 3 && middle.iter().all(|g| g.len() == 2 || g.len() == 3)
        }
    }
}

/// Read an amount in minor units for a currency with `decimals` places. More fractional
/// digits than the currency has is an error, never a rounding.
pub fn parse_amount(raw: &str, decimal: DecimalSep, decimals: u8) -> Result<Money, String> {
    if raw.trim().is_empty() {
        return Err("no amount".into());
    }
    let (signless, negative) = strip_sign(&strip_currency_outer(raw))?;
    let body = strip_currency(&signless);
    if body.is_empty() {
        return Err(format!("“{}” is not an amount", raw.trim()));
    }
    let (dec_char, group_char) = match decimal {
        DecimalSep::Dot => ('.', ','),
        DecimalSep::Comma => (',', '.'),
    };
    let (whole, fraction) = match body.rsplit_once(dec_char) {
        Some((w, f)) => (w, Some(f)),
        None => (body.as_str(), None),
    };
    if whole.contains(dec_char) {
        return Err(format!("“{}” has two decimal separators", raw.trim()));
    }
    let groups: Vec<&str> = whole
        .split(|c: char| c == group_char || is_group_space(c) || is_apostrophe(c))
        .collect();
    if groups.len() > 1 && !grouping_ok(&groups) {
        return Err(format!(
            "“{}” does not read as an amount with “{dec_char}” as the decimal separator",
            raw.trim()
        ));
    }
    let digits: String = groups.concat();
    let fraction = fraction.unwrap_or("");
    if digits.is_empty() && fraction.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(format!("“{}” is not an amount", raw.trim()));
    }
    let plain = if fraction.is_empty() {
        digits
    } else {
        format!("{digits}.{fraction}")
    };
    let money = Money::parse(&plain, decimals).map_err(|e| match e {
        crate::error::AppError::Invalid(m) => m,
        other => other.to_string(),
    })?;
    Ok(if negative { money.neg() } else { money })
}

/// A currency written in front of a sign, as in `EUR -12,50` or `₹ (100)`: move past it so
/// the sign is seen.
fn strip_currency_outer(raw: &str) -> String {
    let t = raw.trim();
    let start = t
        .char_indices()
        .find(|&(_, c)| c.is_ascii_digit() || matches!(c, '-' | '−' | '+' | '(' | '.' | ','))
        .map_or(t.len(), |(i, _)| i);
    let prefix = &t[..start];
    // Keep a prefix that is itself part of the number (nothing), drop letters and symbols.
    if prefix
        .chars()
        .all(|c| !c.is_ascii_digit() && c != '-' && c != '(')
    {
        t[start..].to_string()
    } else {
        t.to_string()
    }
}

/// Which decimal separator a column of amounts uses. Returns the choice and whether the values
/// were ambiguous (every one, like `1,234`, reads both ways); then `Dot` is chosen.
pub fn detect_decimal<'a>(values: impl IntoIterator<Item = &'a str>) -> (DecimalSep, bool) {
    let (mut dot, mut comma) = (0usize, 0usize);
    for raw in values {
        let s: String = raw
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .collect();
        let last_dot = s.rfind('.');
        let last_comma = s.rfind(',');
        match (last_dot, last_comma) {
            (Some(d), Some(c)) => {
                if d > c {
                    dot += 2;
                } else {
                    comma += 2;
                }
            }
            (Some(d), None) => {
                let after = s.len() - d - 1;
                if s.matches('.').count() > 1 {
                    comma += 1;
                } else if after != 3 {
                    dot += 1;
                }
            }
            (None, Some(c)) => {
                let after = s.len() - c - 1;
                if s.matches(',').count() > 1 {
                    // Several commas: grouping, either `1,234,567` or Indian `1,23,456`.
                    dot += 1;
                } else if after != 3 {
                    comma += 1;
                }
            }
            (None, None) => {}
        }
    }
    if comma > dot {
        (DecimalSep::Comma, false)
    } else {
        (DecimalSep::Dot, dot == 0 && comma == 0)
    }
}

// --------------------------------------------------------------------------------- dates

/// The order of day, month and year in a numeric date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateOrder {
    /// 31/12/2026, 31.12.2026, 31-Dec-2026 (India, UK, most of Europe)
    Dmy,
    /// 12/31/2026 (United States)
    Mdy,
    /// 2026-12-31, 2026/12/31
    Ymd,
}

pub const ALL_ORDERS: [DateOrder; 3] = [DateOrder::Dmy, DateOrder::Mdy, DateOrder::Ymd];

/// Month names and abbreviations in English, German, French, Spanish, Italian, Dutch and
/// Portuguese, lower case and without the trailing dot.
const MONTHS: &[(&str, u32)] = &[
    ("jan", 1),
    ("january", 1),
    ("janv", 1),
    ("janvier", 1),
    ("januar", 1),
    ("ene", 1),
    ("enero", 1),
    ("gen", 1),
    ("gennaio", 1),
    ("januari", 1),
    ("janeiro", 1),
    ("feb", 2),
    ("february", 2),
    ("févr", 2),
    ("fevr", 2),
    ("février", 2),
    ("februar", 2),
    ("febrero", 2),
    ("febbraio", 2),
    ("februari", 2),
    ("fev", 2),
    ("fevereiro", 2),
    ("mar", 3),
    ("march", 3),
    ("mär", 3),
    ("märz", 3),
    ("mars", 3),
    ("marzo", 3),
    ("mrt", 3),
    ("maart", 3),
    ("março", 3),
    ("marco", 3),
    ("apr", 4),
    ("april", 4),
    ("avr", 4),
    ("avril", 4),
    ("abr", 4),
    ("abril", 4),
    ("aprile", 4),
    ("may", 5),
    ("mai", 5),
    ("mayo", 5),
    ("mag", 5),
    ("maggio", 5),
    ("mei", 5),
    ("maio", 5),
    ("jun", 6),
    ("june", 6),
    ("juin", 6),
    ("juni", 6),
    ("junio", 6),
    ("giu", 6),
    ("giugno", 6),
    ("junho", 6),
    ("jul", 7),
    ("july", 7),
    ("juil", 7),
    ("juillet", 7),
    ("juli", 7),
    ("julio", 7),
    ("lug", 7),
    ("luglio", 7),
    ("julho", 7),
    ("aug", 8),
    ("august", 8),
    ("août", 8),
    ("aout", 8),
    ("ago", 8),
    ("agosto", 8),
    ("augustus", 8),
    ("sep", 9),
    ("sept", 9),
    ("september", 9),
    ("septembre", 9),
    ("set", 9),
    ("septiembre", 9),
    ("settembre", 9),
    ("setembro", 9),
    ("oct", 10),
    ("october", 10),
    ("octobre", 10),
    ("okt", 10),
    ("oktober", 10),
    ("octubre", 10),
    ("ott", 10),
    ("ottobre", 10),
    ("out", 10),
    ("outubro", 10),
    ("nov", 11),
    ("november", 11),
    ("novembre", 11),
    ("noviembre", 11),
    ("novembro", 11),
    ("dec", 12),
    ("december", 12),
    ("décembre", 12),
    ("decembre", 12),
    ("dez", 12),
    ("dezember", 12),
    ("déc", 12),
    ("dic", 12),
    ("diciembre", 12),
    ("dicembre", 12),
    ("dezembro", 12),
];

fn month_from_name(word: &str) -> Option<u32> {
    let w = word.trim_end_matches('.').to_lowercase();
    MONTHS.iter().find(|(name, _)| *name == w).map(|&(_, m)| m)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

/// Build `YYYY-MM-DD`, checking the day exists (leap years included).
pub fn ymd(year: i32, month: u32, day: u32) -> Option<String> {
    if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

/// A two-digit year: 70–99 are the 1900s, 00–69 the 2000s.
fn full_year(text: &str) -> Option<i32> {
    let n: i32 = text.parse().ok()?;
    match text.len() {
        4 => Some(n),
        2 => Some(if n >= 70 { 1900 + n } else { 2000 + n }),
        _ => None,
    }
}

/// Drop a time of day after the date: `2026-01-15T10:30:00`, `15/01/2026 10:30`.
fn date_part(raw: &str) -> &str {
    let t = raw.trim();
    if let Some(i) = t.find('T')
        && i >= 8
        && t[..i].bytes().all(|b| b.is_ascii_digit() || b == b'-')
    {
        return &t[..i];
    }
    if let Some(colon) = t.find(':')
        && let Some(space) = t[..colon].rfind(char::is_whitespace)
    {
        return t[..space].trim_end();
    }
    t
}

/// Read a date in `order`. Month names (`15 Jan 2026`, `Jan 15, 2026`, `15-janv.-2026`) are
/// understood whatever the order; compact `20260115` is read as year-month-day.
pub fn parse_date(raw: &str, order: DateOrder) -> Option<String> {
    let text = date_part(raw);
    if text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit()) {
        return ymd(
            text[..4].parse().ok()?,
            text[4..6].parse().ok()?,
            text[6..].parse().ok()?,
        );
    }
    let tokens: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.len() != 3 {
        return None;
    }
    if let Some(pos) = tokens
        .iter()
        .position(|t| t.chars().any(char::is_alphabetic))
    {
        let month = month_from_name(tokens[pos])?;
        let numbers: Vec<&str> = tokens
            .iter()
            .enumerate()
            .filter(|&(i, _)| i != pos)
            .map(|(_, t)| *t)
            .collect();
        let (day, year) = if numbers[0].len() == 4 {
            (numbers[1], numbers[0])
        } else {
            (numbers[0], numbers[1])
        };
        return ymd(full_year(year)?, month, day.parse().ok()?);
    }
    if !tokens.iter().all(|t| t.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let (y, m, d) = match order {
        DateOrder::Dmy => (tokens[2], tokens[1], tokens[0]),
        DateOrder::Mdy => (tokens[2], tokens[0], tokens[1]),
        DateOrder::Ymd => (tokens[0], tokens[1], tokens[2]),
    };
    if m.len() > 2 || d.len() > 2 {
        return None;
    }
    ymd(full_year(y)?, m.parse().ok()?, d.parse().ok()?)
}

/// The date orders that read every one of `values`, in `preferred` first. When none reads them
/// all, the order that reads the most comes first; the rest of the rows are then skipped.
pub fn detect_order<'a>(
    values: impl IntoIterator<Item = &'a str> + Clone,
    preferred: DateOrder,
) -> Vec<DateOrder> {
    let mut orders = vec![preferred];
    orders.extend(ALL_ORDERS.iter().copied().filter(|o| *o != preferred));
    let scored: Vec<(DateOrder, usize, usize)> = orders
        .into_iter()
        .map(|o| {
            let (mut ok, mut total) = (0, 0);
            for v in values.clone() {
                total += 1;
                if parse_date(v, o).is_some() {
                    ok += 1;
                }
            }
            (o, ok, total)
        })
        .collect();
    let all: Vec<DateOrder> = scored
        .iter()
        .filter(|(_, ok, total)| ok == total && *total > 0)
        .map(|(o, _, _)| *o)
        .collect();
    if !all.is_empty() {
        return all;
    }
    let best = scored
        .iter()
        .max_by_key(|(_, ok, _)| *ok)
        .map_or(preferred, |(o, _, _)| *o);
    vec![best]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amt(raw: &str, sep: DecimalSep, d: u8) -> i64 {
        parse_amount(raw, sep, d)
            .unwrap_or_else(|e| panic!("{raw}: {e}"))
            .minor()
    }

    #[test]
    fn decodes_utf8_utf16_and_windows_1252() {
        assert_eq!(decode("₹ é".as_bytes()), ("₹ é".into(), Encoding::Utf8));
        assert_eq!(decode(b"\xEF\xBB\xBFabc").0, "abc");
        let mut le = vec![0xFF, 0xFE];
        for u in "Bäcker €".encode_utf16() {
            le.extend(u.to_le_bytes());
        }
        assert_eq!(decode(&le), ("Bäcker €".into(), Encoding::Utf16le));
        let mut be = vec![0xFE, 0xFF];
        for u in "Ünal".encode_utf16() {
            be.extend(u.to_be_bytes());
        }
        assert_eq!(decode(&be), ("Ünal".into(), Encoding::Utf16be));
        // "Café 5€" in Windows-1252.
        assert_eq!(
            decode(b"Caf\xE9 5\x80"),
            ("Café 5€".into(), Encoding::Windows1252)
        );
    }

    #[test]
    fn amounts_in_many_styles() {
        use DecimalSep::*;
        assert_eq!(amt("1,234.56", Dot, 2), 123_456);
        assert_eq!(amt("1,23,456.78", Dot, 2), 12_345_678);
        assert_eq!(amt("₹1,23,456.78", Dot, 2), 12_345_678);
        assert_eq!(amt("1.234,56", Comma, 2), 123_456);
        assert_eq!(amt("1 234,56", Comma, 2), 123_456);
        assert_eq!(amt("1\u{A0}234,56", Comma, 2), 123_456);
        assert_eq!(amt("1\u{202F}234,56 €", Comma, 2), 123_456);
        assert_eq!(amt("1'234.50", Dot, 2), 123_450);
        assert_eq!(amt("CHF 1’234.50", Dot, 2), 123_450);
        assert_eq!(amt("-12.5", Dot, 2), -1_250);
        assert_eq!(amt("12,50-", Comma, 2), -1_250);
        assert_eq!(amt("(1,000.00)", Dot, 2), -100_000);
        assert_eq!(amt("−7", Dot, 2), -700);
        assert_eq!(amt("+7", Dot, 2), 700);
        assert_eq!(amt("EUR -12,50", Comma, 2), -1_250);
        assert_eq!(amt("$ -3.10", Dot, 2), -310);
        assert_eq!(amt("1,234.00 Dr", Dot, 2), -123_400);
        assert_eq!(amt("1,234.00Cr", Dot, 2), 123_400);
        assert_eq!(amt("500 DR", Dot, 2), -50_000);
        assert_eq!(amt("1,500", Dot, 0), 1_500);
        assert_eq!(amt("1.500", Comma, 0), 1_500);
        assert_eq!(amt("12.345", Dot, 3), 12_345, "KWD has 3 decimals");
        assert_eq!(amt(".5", Dot, 2), 50);
    }

    #[test]
    fn wrong_or_unsafe_amounts_are_refused() {
        use DecimalSep::*;
        for (raw, sep, d) in [
            ("", Dot, 2),
            ("abc", Dot, 2),
            ("1,5", Dot, 2),       // not grouping: wrong separator chosen
            ("12.345", Dot, 2),    // more decimals than INR has
            ("1.234.5", Dot, 2),   // two decimal separators
            ("1,2345.00", Dot, 2), // bad grouping
            ("--5", Dot, 2),       // two signs
            ("(5)-", Dot, 2),      // two signs
            ("100", Dot, 9),       // no currency has 9 decimals
        ] {
            assert!(
                parse_amount(raw, sep, d).is_err(),
                "{raw} should be refused"
            );
        }
    }

    #[test]
    fn decimal_separator_is_detected() {
        assert_eq!(
            detect_decimal(["1,234.56", "-12.00"]),
            (DecimalSep::Dot, false)
        );
        assert_eq!(
            detect_decimal(["1.234,56", "-12,00"]),
            (DecimalSep::Comma, false)
        );
        assert_eq!(detect_decimal(["12,5", "3,10"]), (DecimalSep::Comma, false));
        assert_eq!(detect_decimal(["1,23,456.00"]), (DecimalSep::Dot, false));
        assert_eq!(detect_decimal(["1,234", "5"]), (DecimalSep::Dot, true));
        assert_eq!(detect_decimal(["1 234,56"]), (DecimalSep::Comma, false));
    }

    #[test]
    fn dates_in_many_styles() {
        use DateOrder::*;
        let d = |raw: &str, o| parse_date(raw, o);
        assert_eq!(d("31/12/2026", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("31.12.2026", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("12/31/2026", Mdy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("2026-12-31", Ymd).as_deref(), Some("2026-12-31"));
        assert_eq!(d("2026/12/31", Ymd).as_deref(), Some("2026-12-31"));
        assert_eq!(d("20261231", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(
            d("2026-12-31T10:15:00Z", Ymd).as_deref(),
            Some("2026-12-31")
        );
        assert_eq!(d("31/12/2026 10:15", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("31-Dec-2026", Mdy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("Dec 31, 2026", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("31 déc. 2026", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("31. Dezember 2026", Dmy).as_deref(), Some("2026-12-31"));
        assert_eq!(d("1/2'26", Mdy).as_deref(), Some("2026-01-02"), "QIF style");
        assert_eq!(d("05/01/99", Dmy).as_deref(), Some("1999-01-05"));
        assert_eq!(
            d("29/02/2028", Dmy).as_deref(),
            Some("2028-02-29"),
            "leap year"
        );
        assert_eq!(d("29/02/2027", Dmy), None, "not a leap year");
        assert_eq!(d("29/02/2100", Dmy), None, "century rule");
        assert_eq!(d("29/02/2000", Dmy).as_deref(), Some("2000-02-29"));
        assert_eq!(d("31/04/2026", Dmy), None);
        assert_eq!(d("13/13/2026", Dmy), None);
        assert_eq!(d("hello", Dmy), None);
    }

    #[test]
    fn date_order_is_detected() {
        use DateOrder::*;
        assert_eq!(detect_order(["31/12/2026", "01/02/2026"], Mdy), vec![Dmy]);
        assert_eq!(detect_order(["12/31/2026", "01/02/2026"], Dmy), vec![Mdy]);
        assert_eq!(
            detect_order(["01/02/2026", "03/04/2026"], Dmy),
            vec![Dmy, Mdy],
            "ambiguous: both, preferred first"
        );
        assert_eq!(detect_order(["2026-01-31"], Dmy), vec![Ymd]);
        assert_eq!(
            detect_order(["31/12/2026", "bad"], Dmy),
            vec![Dmy],
            "best effort when some rows do not read"
        );
    }
}
