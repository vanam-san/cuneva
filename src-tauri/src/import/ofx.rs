//! OFX statements: 1.x (SGML, where simple elements have no closing tag) and 2.x (XML), and
//! QFX (OFX with Quicken's extra elements). Both versions are read by one tolerant scanner.

use std::collections::BTreeSet;

use super::text::{DateOrder, squash};
use super::{Format, Parsed, RawRow, Sign, Skipped, parsed};
use crate::error::{AppError, AppResult};

#[derive(Debug, PartialEq)]
enum Token {
    Open(String),
    Close(String),
    Text(String),
}

fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';').filter(|&i| i <= 10) else {
            out.push('&');
            rest = after;
            continue;
        };
        let name = &after[..semi];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Split the OFX body into open tags, close tags and text. Processing instructions, comments
/// and the header before `<OFX>` are dropped.
fn tokens(text: &str) -> Vec<Token> {
    let upper = text.to_uppercase();
    let start = upper
        .find("<OFX>")
        .or_else(|| upper.find("<OFX "))
        .unwrap_or(0);
    let body = &text[start..];
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(lt) = rest.find('<') {
        let before = rest[..lt].trim();
        if !before.is_empty() {
            out.push(Token::Text(unescape(before)));
        }
        let after = &rest[lt + 1..];
        if let Some(comment) = after.strip_prefix("!--") {
            rest = comment.find("-->").map_or("", |i| &comment[i + 3..]);
            continue;
        }
        let Some(gt) = after.find('>') else {
            break;
        };
        let tag = after[..gt].trim();
        rest = &after[gt + 1..];
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        let empty = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name = tag.split_whitespace().next().unwrap_or("").to_uppercase();
        if let Some(closed) = name.strip_prefix('/') {
            out.push(Token::Close(closed.to_string()));
        } else if !name.is_empty() {
            out.push(Token::Open(name.clone()));
            if empty {
                out.push(Token::Close(name));
            }
        }
    }
    let tail = rest.trim();
    if !tail.is_empty() {
        out.push(Token::Text(unescape(tail)));
    }
    out
}

/// A transaction's simple elements, by the aggregate they appear in.
#[derive(Default)]
struct Entry {
    line: usize,
    date: String,
    amount: String,
    fitid: String,
    name: String,
    payee_name: String,
    memo: String,
    check: String,
    currency: String,
    orig_currency: String,
}

fn finish(entry: Entry, out: &mut Parsed) {
    if entry.amount.is_empty() {
        out.skipped.push(Skipped {
            line: entry.line,
            reason: "no amount".into(),
        });
        return;
    }
    let mut row = RawRow::new(entry.line);
    // DTPOSTED is YYYYMMDD, optionally followed by a time and a time zone.
    row.date = entry.date.chars().take(8).collect();
    row.amount = entry.amount;
    row.sign = Sign::AsWritten;
    let payee = if entry.payee_name.is_empty() {
        entry.name
    } else {
        entry.payee_name
    };
    row.payee = Some(squash(&payee)).filter(|p| !p.is_empty());
    let mut notes = vec![entry.memo];
    if !entry.check.is_empty() {
        notes.push(format!("Cheque {}", entry.check));
    }
    if !entry.orig_currency.is_empty() {
        notes.push(format!("Originally in {}", entry.orig_currency));
    }
    row.notes = squash(&notes.join(" "));
    row.reference = Some(entry.fitid).filter(|r| !r.trim().is_empty());
    row.currency = Some(entry.currency).filter(|c| !c.is_empty());
    out.rows.push(row);
}

pub fn parse(text: &str) -> AppResult<Parsed> {
    let tokens = tokens(text);
    if !tokens
        .iter()
        .any(|t| matches!(t, Token::Open(n) if n == "OFX"))
    {
        return Err(AppError::Invalid(
            "this does not look like an OFX file (no <OFX> element)".into(),
        ));
    }
    let mut out = parsed(Format::Ofx, DateOrder::Ymd);
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<Entry> = None;
    let mut entries = 0usize;
    let mut currencies = BTreeSet::new();
    let mut accounts = BTreeSet::new();
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            Token::Open(name) => {
                // A simple element: an open tag followed by its value.
                if let Some(Token::Text(value)) = tokens.get(i + 1) {
                    let parent = stack.last().map_or("", String::as_str);
                    let grand = stack.iter().rev().nth(1).map_or("", String::as_str);
                    match (name.as_str(), &mut current) {
                        ("CURDEF", _) => {
                            currencies.insert(value.trim().to_uppercase());
                        }
                        ("ACCTID", _) => {
                            accounts.insert(value.trim().to_string());
                        }
                        ("DTPOSTED", Some(e)) => e.date = value.trim().to_string(),
                        ("TRNAMT", Some(e)) => e.amount = value.trim().to_string(),
                        ("FITID", Some(e)) => e.fitid = value.trim().to_string(),
                        ("NAME", Some(e)) if parent == "PAYEE" => e.payee_name.clone_from(value),
                        ("NAME", Some(e)) => e.name.clone_from(value),
                        ("MEMO", Some(e)) => e.memo.clone_from(value),
                        ("CHECKNUM", Some(e)) => e.check = value.trim().to_string(),
                        ("CURSYM", Some(e)) if parent == "CURRENCY" || grand == "CURRENCY" => {
                            e.currency = value.trim().to_uppercase();
                        }
                        ("CURSYM", Some(e))
                            if parent == "ORIGCURRENCY" || grand == "ORIGCURRENCY" =>
                        {
                            e.orig_currency = value.trim().to_uppercase();
                        }
                        _ => {}
                    }
                    i += 2;
                    // XML closes simple elements too; skip that close tag.
                    if matches!(tokens.get(i), Some(Token::Close(c)) if c == name) {
                        i += 1;
                    }
                    continue;
                }
                if name == "STMTTRN" {
                    if let Some(open) = current.take() {
                        finish(open, &mut out);
                    }
                    entries += 1;
                    current = Some(Entry {
                        line: entries,
                        ..Default::default()
                    });
                }
                stack.push(name.clone());
            }
            Token::Close(name) => {
                if let Some(pos) = stack.iter().rposition(|n| n == name) {
                    stack.truncate(pos);
                }
                if name == "STMTTRN"
                    && let Some(done) = current.take()
                {
                    finish(done, &mut out);
                }
            }
            Token::Text(_) => {}
        }
        i += 1;
    }
    if let Some(open) = current.take() {
        finish(open, &mut out);
    }
    if currencies.len() > 1 {
        out.warnings.push(format!(
            "the file has statements in several currencies ({}); only rows in the account's currency are imported",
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

    const SGML: &str = "OFXHEADER:100\r\nDATA:OFXSGML\r\nVERSION:102\r\nCHARSET:1252\r\n\r\n\
<OFX><SIGNONMSGSRSV1><SONRS><STATUS><CODE>0<SEVERITY>INFO</STATUS><DTSERVER>20260131</SONRS></SIGNONMSGSRSV1>\
<BANKMSGSRSV1><STMTTRNRS><TRNUID>1<STMTRS><CURDEF>EUR<BANKACCTFROM><BANKID>1<ACCTID>42<ACCTTYPE>CHECKING</BANKACCTFROM>\
<BANKTRANLIST><DTSTART>20260101<DTEND>20260131\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260105120000.000[+1:CET]<TRNAMT>-12.50<FITID>A1<NAME>Caf&eacute; &amp; Bar<MEMO>Lunch</STMTTRN>\
<STMTTRN><TRNTYPE>CREDIT<DTPOSTED>20260110<TRNAMT>1000.00<FITID>A2<PAYEE><NAME>Employer GmbH<ADDR1>x</PAYEE><CHECKNUM>77</STMTTRN>\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260111<TRNAMT>-5.00<FITID>A3<NAME>Shop<CURRENCY><CURRATE>1.1<CURSYM>USD</CURRENCY></STMTTRN>\
<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20260112<FITID>A4<NAME>No amount</STMTTRN>\
</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";

    #[test]
    fn reads_ofx_1_sgml() {
        let p = parse(SGML).unwrap();
        assert_eq!(p.currency.as_deref(), Some("EUR"));
        assert_eq!(p.rows.len(), 3);
        let a = &p.rows[0];
        assert_eq!((a.date.as_str(), a.amount.as_str()), ("20260105", "-12.50"));
        assert_eq!(a.reference.as_deref(), Some("A1"));
        // `&eacute;` is not an XML entity and stays as written; `&amp;` is decoded.
        assert_eq!(a.payee.as_deref(), Some("Caf&eacute; & Bar"));
        assert_eq!(a.notes, "Lunch");
        let b = &p.rows[1];
        assert_eq!(b.payee.as_deref(), Some("Employer GmbH"));
        assert_eq!(b.notes, "Cheque 77");
        assert_eq!(p.rows[2].currency.as_deref(), Some("USD"));
        assert_eq!(
            p.skipped,
            vec![Skipped {
                line: 4,
                reason: "no amount".into()
            }]
        );
    }

    #[test]
    fn reads_ofx_2_xml() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<?OFX OFXHEADER="200" VERSION="220" SECURITY="NONE"?>
<OFX>
  <CREDITCARDMSGSRSV1><CCSTMTTRNRS><CCSTMTRS>
    <CURDEF>USD</CURDEF>
    <CCACCTFROM><ACCTID>9999</ACCTID></CCACCTFROM>
    <BANKTRANLIST>
      <STMTTRN>
        <TRNTYPE>DEBIT</TRNTYPE><DTPOSTED>20260201</DTPOSTED><TRNAMT>-42.10</TRNAMT>
        <FITID>X-1</FITID><NAME>Book &lt;Store&gt;</NAME><MEMO/>
        <ORIGCURRENCY><CURRATE>0.92</CURRATE><CURSYM>EUR</CURSYM></ORIGCURRENCY>
      </STMTTRN>
      <STMTTRN>
        <TRNTYPE>CREDIT</TRNTYPE><DTPOSTED>20260203</DTPOSTED><TRNAMT>100</TRNAMT>
        <FITID>X-2</FITID><NAME>Refund</NAME>
      </STMTTRN>
    </BANKTRANLIST>
  </CCSTMTRS></CCSTMTTRNRS></CREDITCARDMSGSRSV1>
</OFX>"#;
        let p = parse(xml).unwrap();
        assert_eq!(p.currency.as_deref(), Some("USD"));
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.rows[0].payee.as_deref(), Some("Book <Store>"));
        assert_eq!(p.rows[0].notes, "Originally in EUR");
        assert_eq!(p.rows[0].currency, None, "amount already in USD");
        assert_eq!(p.rows[1].amount, "100");
        assert!(p.skipped.is_empty());
    }

    #[test]
    fn not_ofx_is_refused() {
        assert!(parse("Date,Amount\n").is_err());
    }
}
