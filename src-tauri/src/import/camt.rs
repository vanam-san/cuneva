//! ISO 20022 bank-to-customer statements: CAMT.053 (statement), and the same entries in
//! CAMT.052 (intraday report) and CAMT.054 (notification). Versions 001.02 to 001.13 differ
//! in a few element names (`Sts` text or `Sts/Cd`, `Cdtr/Nm` or `Cdtr/Pty/Nm`); both are read.

use std::collections::BTreeSet;

use quick_xml::Reader;
use quick_xml::XmlVersion;
use quick_xml::events::Event;

use super::text::{DateOrder, DecimalSep, squash};
use super::{Format, Parsed, RawRow, Sign, Skipped, parsed};
use crate::error::{AppError, AppResult};

/// Deepest element nesting accepted (CAMT needs about 12).
const MAX_DEPTH: usize = 64;

/// A small element tree: local names (namespace prefixes dropped), attributes and text.
#[derive(Debug, Default)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    fn path(&self, path: &[&str]) -> Option<&Node> {
        path.iter().try_fold(self, |node, name| node.child(name))
    }

    fn text_at(&self, path: &[&str]) -> Option<&str> {
        self.path(path)
            .map(|n| n.text.trim())
            .filter(|t| !t.is_empty())
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

fn local(name: impl AsRef<str>) -> String {
    name.as_ref().to_string()
}

fn xml_error(e: impl std::fmt::Display) -> AppError {
    AppError::Invalid(format!("the XML file is damaged: {e}"))
}

fn tree(text: &str) -> AppResult<Node> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(true);
    let mut stack = vec![Node::default()];
    loop {
        match reader.read_event().map_err(xml_error)? {
            Event::Start(e) | Event::Empty(e) if stack.len() > MAX_DEPTH => {
                let _ = e;
                return Err(AppError::Invalid(
                    "the XML file is nested too deeply".into(),
                ));
            }
            Event::Start(e) => {
                let mut node = Node {
                    name: local(e.local_name()),
                    ..Default::default()
                };
                for attr in e.attributes().flatten() {
                    let value = attr
                        .normalized_value(XmlVersion::Implicit1_0)
                        .map_err(xml_error)?
                        .into_owned();
                    node.attrs.push((local(attr.key.local_name()), value));
                }
                stack.push(node);
            }
            Event::Empty(e) => {
                let node = Node {
                    name: local(e.local_name()),
                    ..Default::default()
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                }
            }
            Event::End(_) => {
                let node = stack.pop().ok_or_else(|| xml_error("unbalanced tags"))?;
                let parent = stack
                    .last_mut()
                    .ok_or_else(|| xml_error("unbalanced tags"))?;
                parent.children.push(node);
            }
            Event::Text(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t.xml10_content());
                }
            }
            Event::CData(c) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&c.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                let name = r.into_inner();
                let ch = match name.as_ref() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    other => other
                        .strip_prefix("#x")
                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                        .or_else(|| other.strip_prefix('#').and_then(|d| d.parse().ok()))
                        .and_then(char::from_u32),
                };
                if let (Some(c), Some(node)) = (ch, stack.last_mut()) {
                    node.text.push(c);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err(xml_error("the file ends inside an element"));
    }
    Ok(stack.pop().unwrap_or_default())
}

/// The first party name among `paths`.
fn name<'a>(node: &'a Node, paths: &[&[&str]]) -> Option<&'a str> {
    paths.iter().find_map(|p| node.text_at(p))
}

fn entry_row(entry: &Node, line: usize, out: &mut Parsed) {
    let skip = |out: &mut Parsed, reason: &str| {
        out.skipped.push(Skipped {
            line,
            reason: reason.into(),
        });
    };
    let status = entry
        .text_at(&["Sts", "Cd"])
        .or_else(|| entry.text_at(&["Sts"]))
        .unwrap_or("BOOK");
    if !status.eq_ignore_ascii_case("BOOK") {
        skip(
            out,
            "the entry is not booked yet (pending or information only)",
        );
        return;
    }
    let Some(amount) = entry.child("Amt") else {
        skip(out, "no amount");
        return;
    };
    let credit = match entry.text_at(&["CdtDbtInd"]) {
        Some("CRDT") => true,
        Some("DBIT") => false,
        _ => {
            skip(out, "no credit or debit indicator");
            return;
        }
    };
    let reversal = entry
        .text_at(&["RvslInd"])
        .is_some_and(|r| r.eq_ignore_ascii_case("true"));
    let date = entry
        .text_at(&["BookgDt", "Dt"])
        .or_else(|| entry.text_at(&["BookgDt", "DtTm"]))
        .or_else(|| entry.text_at(&["ValDt", "Dt"]))
        .or_else(|| entry.text_at(&["ValDt", "DtTm"]))
        .unwrap_or("");

    let details: Vec<&Node> = entry
        .all("NtryDtls")
        .flat_map(|d| d.all("TxDtls"))
        .collect();
    let tx = details.first().copied();
    let money_in = credit != reversal;
    let party = tx.and_then(|t| {
        if money_in {
            name(
                t,
                &[
                    &["RltdPties", "Dbtr", "Nm"],
                    &["RltdPties", "Dbtr", "Pty", "Nm"],
                    &["RltdPties", "UltmtDbtr", "Nm"],
                    &["RltdPties", "UltmtDbtr", "Pty", "Nm"],
                ],
            )
        } else {
            name(
                t,
                &[
                    &["RltdPties", "Cdtr", "Nm"],
                    &["RltdPties", "Cdtr", "Pty", "Nm"],
                    &["RltdPties", "UltmtCdtr", "Nm"],
                    &["RltdPties", "UltmtCdtr", "Pty", "Nm"],
                ],
            )
        }
    });
    let mut notes: Vec<String> = tx
        .map(|t| {
            t.path(&["RmtInf"])
                .map(|r| r.all("Ustrd").map(|u| u.text.clone()).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    if notes.is_empty()
        && let Some(info) = tx.and_then(|t| t.text_at(&["AddtlTxInf"]))
    {
        notes.push(info.to_string());
    }
    if notes.is_empty()
        && let Some(info) = entry.text_at(&["AddtlNtryInf"])
    {
        notes.push(info.to_string());
    }
    if details.len() > 1 {
        notes.push(format!("({} payments in this entry)", details.len()));
    }
    let reference = entry
        .text_at(&["AcctSvcrRef"])
        .or_else(|| entry.text_at(&["NtryRef"]))
        .or_else(|| tx.and_then(|t| t.text_at(&["Refs", "AcctSvcrRef"])))
        .or_else(|| tx.and_then(|t| t.text_at(&["Refs", "EndToEndId"])))
        .filter(|r| !r.eq_ignore_ascii_case("NOTPROVIDED"));

    let mut row = RawRow::new(line);
    row.date = date.chars().take(10).collect();
    row.amount = amount.text.trim().to_string();
    row.sign = if money_in { Sign::In } else { Sign::Out };
    row.currency = amount.attr("Ccy").map(str::to_uppercase);
    row.payee = party.map(squash).filter(|p| !p.is_empty());
    row.notes = squash(&notes.join(" "));
    row.reference = reference.map(str::to_string);
    out.rows.push(row);
}

pub fn parse(text: &str) -> AppResult<Parsed> {
    let root = tree(text)?;
    let document = root
        .child("Document")
        .ok_or_else(|| AppError::Invalid("this is not an ISO 20022 (CAMT) statement".into()))?;
    let message = document
        .child("BkToCstmrStmt")
        .or_else(|| document.child("BkToCstmrAcctRpt"))
        .or_else(|| document.child("BkToCstmrDbtCdtNtfctn"))
        .ok_or_else(|| {
            AppError::Invalid("this is not a CAMT.053, CAMT.052 or CAMT.054 statement".into())
        })?;
    let mut out = parsed(Format::Camt053, DateOrder::Ymd);
    out.decimal = Some(DecimalSep::Dot);
    let mut currencies = BTreeSet::new();
    let mut accounts = BTreeSet::new();
    let mut line = 0;
    for statement in message
        .children
        .iter()
        .filter(|c| matches!(c.name.as_str(), "Stmt" | "Rpt" | "Ntfctn"))
    {
        if let Some(account) = statement
            .text_at(&["Acct", "Id", "IBAN"])
            .or_else(|| statement.text_at(&["Acct", "Id", "Othr", "Id"]))
        {
            accounts.insert(account.to_string());
        }
        let currency = statement
            .text_at(&["Acct", "Ccy"])
            .map(str::to_uppercase)
            .or_else(|| {
                statement
                    .all("Ntry")
                    .find_map(|n| n.child("Amt").and_then(|a| a.attr("Ccy")))
                    .map(str::to_uppercase)
            });
        if let Some(c) = currency {
            currencies.insert(c);
        }
        for entry in statement.all("Ntry") {
            line += 1;
            entry_row(entry, line, &mut out);
        }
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

    const CAMT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08">
 <BkToCstmrStmt>
  <GrpHdr><MsgId>M1</MsgId><CreDtTm>2026-02-01T08:00:00</CreDtTm></GrpHdr>
  <Stmt>
   <Id>S1</Id>
   <Acct><Id><IBAN>DE89370400440532013000</IBAN></Id><Ccy>EUR</Ccy></Acct>
   <Ntry>
    <Amt Ccy="EUR">1234.56</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>BOOK</Cd></Sts>
    <BookgDt><Dt>2026-01-15</Dt></BookgDt><ValDt><Dt>2026-01-16</Dt></ValDt>
    <AcctSvcrRef>REF-1</AcctSvcrRef>
    <NtryDtls><TxDtls>
     <RltdPties><Cdtr><Pty><Nm>Hausverwaltung M&amp;M</Nm></Pty></Cdtr></RltdPties>
     <RmtInf><Ustrd>Miete Januar</Ustrd><Ustrd>Wohnung 3</Ustrd></RmtInf>
    </TxDtls></NtryDtls>
   </Ntry>
   <Ntry>
    <Amt Ccy="EUR">2500.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts>BOOK</Sts>
    <BookgDt><DtTm>2026-01-30T10:00:00</DtTm></BookgDt>
    <NtryDtls><TxDtls>
     <Refs><EndToEndId>E2E-9</EndToEndId></Refs>
     <RltdPties><Dbtr><Nm>Arbeitgeber AG</Nm></Dbtr></RltdPties>
    </TxDtls></NtryDtls>
    <AddtlNtryInf>GEHALT</AddtlNtryInf>
   </Ntry>
   <Ntry>
    <Amt Ccy="EUR">10.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><RvslInd>true</RvslInd><Sts>BOOK</Sts>
    <BookgDt><Dt>2026-01-31</Dt></BookgDt><NtryRef>R3</NtryRef>
   </Ntry>
   <Ntry>
    <Amt Ccy="EUR">5.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts><Cd>PDNG</Cd></Sts>
    <BookgDt><Dt>2026-02-01</Dt></BookgDt>
   </Ntry>
   <Ntry>
    <Amt Ccy="USD">7.00</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts>BOOK</Sts>
    <BookgDt><Dt>2026-02-01</Dt></BookgDt>
    <NtryDtls><TxDtls/><TxDtls/></NtryDtls>
   </Ntry>
  </Stmt>
 </BkToCstmrStmt>
</Document>"#;

    #[test]
    fn reads_booked_entries() {
        let p = parse(CAMT).unwrap();
        assert_eq!(p.currency.as_deref(), Some("EUR"));
        assert_eq!(p.decimal, Some(DecimalSep::Dot));
        assert_eq!(p.rows.len(), 4);
        let rent = &p.rows[0];
        assert_eq!(rent.date, "2026-01-15");
        assert_eq!((rent.amount.as_str(), rent.sign), ("1234.56", Sign::Out));
        assert_eq!(rent.payee.as_deref(), Some("Hausverwaltung M&M"));
        assert_eq!(rent.notes, "Miete Januar Wohnung 3");
        assert_eq!(rent.reference.as_deref(), Some("REF-1"));
        let salary = &p.rows[1];
        assert_eq!(salary.date, "2026-01-30");
        assert_eq!(salary.sign, Sign::In);
        assert_eq!(salary.payee.as_deref(), Some("Arbeitgeber AG"));
        assert_eq!(salary.notes, "GEHALT");
        assert_eq!(salary.reference.as_deref(), Some("E2E-9"));
        assert_eq!(p.rows[2].sign, Sign::In, "a reversed debit is money in");
        assert_eq!(p.rows[2].reference.as_deref(), Some("R3"));
        assert_eq!(p.rows[3].currency.as_deref(), Some("USD"));
        assert_eq!(p.rows[3].notes, "(2 payments in this entry)");
        assert_eq!(p.skipped.len(), 1);
        assert_eq!(p.skipped[0].line, 4);
    }

    #[test]
    fn other_xml_is_refused() {
        assert!(parse("<?xml version=\"1.0\"?><Document><Other/></Document>").is_err());
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("not xml at all").is_err());
    }
}
