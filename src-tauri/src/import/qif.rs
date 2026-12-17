//! QIF (Quicken Interchange Format) bank, cash and card sections. Investment and list sections
//! are skipped. Split lines are not imported: each transaction is imported with its total.

use super::text::{DateOrder, squash};
use super::{Format, Parsed, RawRow, Sign, Skipped, parsed};
use crate::error::AppResult;
use crate::models::ClearedState;

/// Section types that hold bank-style transactions.
const BANK_TYPES: &[&str] = &["bank", "cash", "ccard", "oth a", "oth l", "invoice"];

#[derive(Default)]
struct Record {
    line: usize,
    date: String,
    amount: String,
    payee: String,
    memo: String,
    number: String,
    category: String,
    cleared: String,
    split: bool,
}

pub fn parse(text: &str) -> AppResult<Parsed> {
    let mut out = parsed(Format::Qif, DateOrder::Mdy);
    let mut section_ok = false;
    let mut in_account_block = false;
    let mut accounts = 0usize;
    let mut skipped_sections = Vec::new();
    let mut had_splits = false;
    let mut current = Record::default();
    let mut started = false;

    for (index, raw_line) in text.lines().enumerate() {
        let line_no = index + 1;
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('!') {
            let lower = header.trim().to_lowercase();
            if let Some(kind) = lower.strip_prefix("type:") {
                let kind = kind.trim();
                section_ok = BANK_TYPES.contains(&kind);
                if !section_ok && !skipped_sections.iter().any(|s| s == kind) {
                    skipped_sections.push(kind.to_string());
                }
                in_account_block = false;
            } else if lower == "account" {
                in_account_block = true;
                accounts += 1;
            }
            // !Option and !Clear lines change nothing here.
            continue;
        }
        let (code, value) = line.split_at(line.chars().next().map_or(0, char::len_utf8));
        if in_account_block {
            if code == "^" {
                in_account_block = false;
            }
            continue;
        }
        if !section_ok {
            continue;
        }
        if code == "^" {
            if started {
                let record = std::mem::take(&mut current);
                had_splits |= record.split;
                push(record, &mut out);
            }
            started = false;
            continue;
        }
        if !started {
            current.line = line_no;
            started = true;
        }
        match code {
            "D" => current.date = value.trim().replace(' ', ""),
            "T" => current.amount = value.trim().to_string(),
            "U" if current.amount.is_empty() => current.amount = value.trim().to_string(),
            "P" => current.payee = value.to_string(),
            "M" => current.memo = value.to_string(),
            "N" => current.number = value.trim().to_string(),
            "L" => current.category = value.trim().to_string(),
            "C" => current.cleared = value.trim().to_string(),
            "S" | "E" | "$" => current.split = true,
            _ => {}
        }
    }
    if started {
        had_splits |= current.split;
        push(current, &mut out);
    }
    if !skipped_sections.is_empty() {
        out.warnings.push(format!(
            "these sections were not imported: {}",
            skipped_sections.join(", ")
        ));
    }
    if had_splits {
        out.warnings.push(
            "split details were not imported; each transaction is imported with its total".into(),
        );
    }
    if accounts > 1 {
        out.warnings.push(format!(
            "the file has {accounts} accounts; all of their transactions go into the account you chose"
        ));
    }
    Ok(out)
}

fn push(record: Record, out: &mut Parsed) {
    if record.amount.is_empty() {
        out.skipped.push(Skipped {
            line: record.line,
            reason: "no amount".into(),
        });
        return;
    }
    let mut row = RawRow::new(record.line);
    row.date = record.date;
    row.amount = record.amount;
    row.sign = Sign::AsWritten;
    row.payee = Some(squash(&record.payee)).filter(|p| !p.is_empty());
    let mut notes = vec![record.memo];
    if let Some(account) = record
        .category
        .strip_prefix('[')
        .and_then(|c| c.split(']').next())
    {
        notes.push(format!("Transfer: {account}"));
    }
    if !record.number.is_empty() {
        notes.push(format!("No. {}", record.number));
    }
    row.notes = squash(&notes.join(" "));
    row.cleared = match record.cleared.to_lowercase().as_str() {
        "x" | "r" => ClearedState::Reconciled,
        _ => ClearedState::Cleared,
    };
    out.rows.push(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bank_records_and_skips_other_sections() {
        let text = "!Option:AutoSwitch\n!Account\nNChecking\nTBank\n^\n!Clear:AutoSwitch\n\
!Type:Bank\nD1/ 5'26\nT-1,234.56\nPGrocer\nMWeekly shop\nLFood:Groceries\nC*\n^\n\
D01/31/2026\nU2,500.00\nT2,500.00\nPEmployer\nN1001\nCX\n^\n\
D2/1'26\nT-300.00\nPSplit store\nSFood\n$-100.00\nSHome\n$-200.00\n^\n\
D2/2'26\nT-50.00\nL[Savings]\n^\n\
D2/3'26\nPNo amount\n^\n\
!Type:Invst\nD2/4'26\nNBuy\nYACME\nT100\n^\n";
        let p = parse(text).unwrap();
        assert_eq!(p.rows.len(), 4);
        assert_eq!(p.rows[0].date, "1/5'26");
        assert_eq!(p.rows[0].amount, "-1,234.56");
        assert_eq!(p.rows[0].payee.as_deref(), Some("Grocer"));
        assert_eq!(p.rows[0].notes, "Weekly shop");
        assert_eq!(p.rows[1].cleared, ClearedState::Reconciled);
        assert_eq!(p.rows[1].notes, "No. 1001");
        assert_eq!(p.rows[2].amount, "-300.00", "split imported with its total");
        assert_eq!(p.rows[3].notes, "Transfer: Savings");
        assert_eq!(p.skipped.len(), 1);
        assert_eq!(p.skipped[0].reason, "no amount");
        assert_eq!(p.warnings.len(), 2, "{:?}", p.warnings);
        assert_eq!(p.preferred_order, DateOrder::Mdy);
    }

    #[test]
    fn last_record_without_caret_is_kept() {
        let p = parse("!Type:CCard\nD03/04/2026\nT-9.99\nPApp store").unwrap();
        assert_eq!(p.rows.len(), 1);
    }
}
