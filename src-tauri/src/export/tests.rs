//! Gate tests: exported XLSX, JSON and CSV files read back to the same rows and amounts. The
//! XLSX is read with `calamine`, an independent reader, not with the writer's own code.

use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};
use rusqlite::Connection;

use super::*;
use crate::database::repo::transactions::tests::{account, category, m, plain, transfer};
use crate::database::repo::{payees, tags, transactions};
use crate::database::test_conn;
use crate::models::{PayeeInput, SplitInput, TagInput};

/// A ledger with every kind of row: plain, split, transfer, and currencies with 0, 2 and 3
/// decimal places. Returns (top-level rows, flat rows).
fn ledger(conn: &mut Connection) -> (usize, usize) {
    let inr = account(conn, "Bank ₹", "INR", true);
    let cash = account(conn, "Cash", "INR", true);
    let jpy = account(conn, "Yen wallet", "JPY", false);
    let kwd = account(conn, "Dinar", "KWD", false);
    let food = category(conn, 4);
    let rent = category(conn, 5);
    let cafe = payees::create(
        conn,
        &PayeeInput {
            name: "Café 漢字, \"quoted\"".into(),
            default_category_id: None,
        },
    )
    .unwrap();
    let tag = tags::create(
        conn,
        &TagInput {
            name: "trip".into(),
            color: None,
        },
    )
    .unwrap();

    let mut a = plain(&inr, "2026-01-05", -123_450);
    a.payee_id = Some(cafe.id.clone());
    a.category_id = Some(food.clone());
    a.notes = "=SUM(A1) and a\nnew line".into();
    a.tag_ids = vec![tag.id];
    transactions::create(conn, &a).unwrap();
    let mut s = plain(&inr, "2026-01-06", -30_000);
    s.splits = vec![
        SplitInput {
            amount: m(-10_000),
            category_id: Some(food),
            payee_id: None,
            notes: "part one".into(),
        },
        SplitInput {
            amount: m(-20_000),
            category_id: Some(rent),
            payee_id: None,
            notes: String::new(),
        },
    ];
    transactions::create(conn, &s).unwrap();
    transactions::create_transfer(conn, &transfer(&inr, &cash, 500_000)).unwrap();
    transactions::create(conn, &plain(&jpy, "2026-01-07", -1_500)).unwrap();
    transactions::create(conn, &plain(&kwd, "2026-01-08", 12_345)).unwrap();
    (6, 7)
}

fn sum_by_currency(rows: impl Iterator<Item = (String, i64)>) -> Vec<(String, i64)> {
    let mut map = std::collections::BTreeMap::new();
    for (c, a) in rows {
        *map.entry(c).or_insert(0) += a;
    }
    map.into_iter().collect()
}

fn expected(conn: &Connection) -> Vec<(String, i64)> {
    conn.prepare(
        "SELECT a.currency, sum(t.amount) FROM transactions t JOIN accounts a ON a.id = t.account_id
          WHERE t.parent_id IS NULL GROUP BY a.currency ORDER BY a.currency",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn decimals(currency: &str) -> u32 {
    match currency {
        "JPY" => 0,
        "KWD" => 3,
        _ => 2,
    }
}

fn minor(text: &str, currency: &str) -> i64 {
    Money::parse(text, decimals(currency) as u8)
        .unwrap()
        .minor()
}

#[test]
fn xlsx_reads_back_with_calamine() {
    let mut conn = test_conn();
    let (_, flat) = ledger(&mut conn);
    let (bytes, count) = export(&conn, ExportFormat::Xlsx, &TransactionFilter::default()).unwrap();
    assert_eq!(count, 6);
    let mut book = Xlsx::new(Cursor::new(bytes)).expect("a valid XLSX");
    let range = book.worksheet_range("Transactions").unwrap();
    let rows: Vec<&[Data]> = range.rows().collect();
    assert_eq!(rows.len(), flat + 1, "header and one row per ledger line");
    let header: Vec<String> = rows[0].iter().map(|c| c.to_string()).collect();
    assert_eq!(header, HEADER);

    let text = |c: &Data| c.to_string();
    let mut amounts = Vec::new();
    for row in &rows[1..] {
        let currency = text(&row[5]);
        let value = match &row[4] {
            Data::Float(f) => *f,
            Data::Int(i) => *i as f64,
            other => panic!("amount is not a number: {other:?}"),
        };
        let scaled = value * 10f64.powi(decimals(&currency) as i32);
        assert!((scaled - scaled.round()).abs() < 1e-6, "{value} is exact");
        amounts.push((currency, scaled.round() as i64));
        let serial = match &row[0] {
            Data::DateTime(d) => d.as_f64(),
            Data::Float(f) => *f,
            other => panic!("date is not a date: {other:?}"),
        };
        assert!(
            serial > 46_000.0 && serial < 46_100.0,
            "a January 2026 date"
        );
    }
    assert_eq!(sum_by_currency(amounts.into_iter()), expected(&conn));

    let cafe = rows
        .iter()
        .find(|r| text(&r[2]).starts_with("Café"))
        .expect("the café row");
    assert_eq!(text(&cafe[2]), "Café 漢字, \"quoted\"");
    assert_eq!(
        text(&cafe[7]),
        "=SUM(A1) and a\nnew line",
        "kept as text, not a formula"
    );
    assert_eq!(text(&cafe[8]), "trip");
    assert_eq!(text(&cafe[1]), "Bank ₹");
    let parts: Vec<_> = rows
        .iter()
        .filter(|r| text(&r[10]).ends_with("of 2"))
        .collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(
        text(&parts[0][11]),
        text(&parts[1][11]),
        "parts share the split's id"
    );
    let transfers = rows[1..].iter().filter(|r| !text(&r[9]).is_empty()).count();
    assert_eq!(transfers, 2);
}

#[test]
fn json_reads_back() {
    let mut conn = test_conn();
    let (top, _) = ledger(&mut conn);
    let (bytes, count) = export(&conn, ExportFormat::Json, &TransactionFilter::default()).unwrap();
    assert_eq!(count, top);
    let doc: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(doc["format"], JSON_FORMAT);
    assert_eq!(doc["version"], JSON_VERSION);
    assert_eq!(doc["count"], top);
    let list = doc["transactions"].as_array().unwrap();
    assert_eq!(list.len(), top);
    let sums = sum_by_currency(list.iter().map(|t| {
        let currency = t["account"]["currency"].as_str().unwrap().to_string();
        let minor_units = t["amountMinor"].as_i64().unwrap();
        // The decimal text and the minor units agree.
        assert_eq!(minor(t["amount"].as_str().unwrap(), &currency), minor_units);
        (currency, minor_units)
    }));
    assert_eq!(sums, expected(&conn));
    let split = list
        .iter()
        .find(|t| !t["splits"].as_array().unwrap().is_empty())
        .unwrap();
    let parts: i64 = split["splits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["amountMinor"].as_i64().unwrap())
        .sum();
    assert_eq!(parts, split["amountMinor"].as_i64().unwrap());
    let kwd = list
        .iter()
        .find(|t| t["account"]["currency"] == "KWD")
        .unwrap();
    assert_eq!(kwd["amount"], "12.345");
    let jpy = list
        .iter()
        .find(|t| t["account"]["currency"] == "JPY")
        .unwrap();
    assert_eq!(jpy["amount"], "-1500");
}

#[test]
fn csv_reads_back_and_guards_formulas() {
    let mut conn = test_conn();
    let (_, flat) = ledger(&mut conn);
    let (bytes, _) = export(&conn, ExportFormat::Csv, &TransactionFilter::default()).unwrap();
    assert!(
        bytes.starts_with("\u{feff}".as_bytes()),
        "UTF-8 byte-order mark"
    );
    let text = std::str::from_utf8(&bytes[3..]).unwrap();
    let mut reader = ::csv::ReaderBuilder::new().from_reader(text.as_bytes());
    let header: Vec<String> = reader
        .headers()
        .unwrap()
        .iter()
        .map(str::to_string)
        .collect();
    assert_eq!(header, HEADER);
    let rows: Vec<::csv::StringRecord> = reader.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), flat);
    let sums = sum_by_currency(rows.iter().map(|r| (r[5].to_string(), minor(&r[4], &r[5]))));
    assert_eq!(sums, expected(&conn));
    let cafe = rows.iter().find(|r| r[2].starts_with("Café")).unwrap();
    assert_eq!(&cafe[2], "Café 漢字, \"quoted\"");
    assert_eq!(&cafe[7], "'=SUM(A1) and a\nnew line", "formula guarded");
    assert!(cafe[4].starts_with('-'), "amounts are not guarded");
}

#[test]
fn export_follows_the_filter() {
    let mut conn = test_conn();
    ledger(&mut conn);
    let jpy_only = TransactionFilter {
        min_amount: Some(m(-2_000)),
        max_amount: Some(m(-1_000)),
        ..Default::default()
    };
    let (_, count) = export(&conn, ExportFormat::Json, &jpy_only).unwrap();
    assert_eq!(count, 1);
}

#[test]
fn csv_fields_follow_rfc_4180() {
    assert_eq!(csv_field("plain", false), "plain");
    assert_eq!(csv_field("a,b", false), "\"a,b\"");
    assert_eq!(csv_field("say \"hi\"", false), "\"say \"\"hi\"\"\"");
    assert_eq!(csv_field("+1 phone", false), "'+1 phone");
    assert_eq!(csv_field("-12.50", true), "-12.50");
}

/// Phase 8 gate: each Reports view saved as Excel reads back with calamine as typed cells
/// (numbers and dates), and its amounts add up to the report's own totals.
#[test]
fn report_views_read_back_with_calamine() {
    use crate::database::repo::reports::{self, ReportInput};
    use crate::export::report::{ReportView, UNCATEGORISED, category_names, workbook};

    let mut conn = test_conn();
    ledger(&mut conn);
    let input = ReportInput {
        from: "2026-01-01".into(),
        to: "2026-02-28".into(),
    };
    let report = reports::run(&conn, &input).unwrap();
    assert!(
        report.income.minor() != 0 || report.expense.minor() != 0,
        "the ledger has INR flows"
    );
    let names = category_names(&conn).unwrap();
    let scale = 10f64.powi(i32::from(report.decimals));
    let number = |c: &Data| -> i64 {
        let v = match c {
            Data::Float(f) => *f,
            Data::Int(i) => *i as f64,
            other => panic!("amount is not a number: {other:?}"),
        };
        let scaled = v * scale;
        assert!((scaled - scaled.round()).abs() < 1e-6, "{v} is exact");
        scaled.round() as i64
    };
    let is_date = |c: &Data| matches!(c, Data::DateTime(_));
    let sum = |rows: &[&[Data]], col: usize| rows.iter().map(|r| number(&r[col])).sum::<i64>();

    for view in [
        ReportView::Spending,
        ReportView::Flow,
        ReportView::Cash,
        ReportView::Worth,
        ReportView::Trends,
    ] {
        let (bytes, count) = workbook(&report, view, &names).unwrap();
        let mut book = Xlsx::new(Cursor::new(bytes)).expect("a valid XLSX");
        let range = book.worksheet_range(view.title()).unwrap();
        let all: Vec<&[Data]> = range.rows().collect();
        let rows = &all[1..];
        assert_eq!(rows.len(), count, "{view:?}: one row per entry");
        let header: Vec<String> = all[0].iter().map(|c| c.to_string()).collect();
        assert!(
            header
                .iter()
                .skip(1)
                .any(|h| h.ends_with(&format!("({})", report.currency))),
            "{view:?}: {header:?}"
        );
        match view {
            ReportView::Spending => {
                assert_eq!(count, report.spending.len());
                let spent: i64 = report.spending.iter().map(|s| s.amount.minor()).sum();
                assert_eq!(sum(rows, 1), spent);
                for (row, s) in rows.iter().zip(&report.spending) {
                    let want = s
                        .category_id
                        .as_ref()
                        .map_or(UNCATEGORISED, |id| names[id].as_str());
                    assert_eq!(row[0].to_string(), want);
                }
            }
            ReportView::Flow | ReportView::Cash => {
                assert_eq!(count, report.months.len());
                assert!(rows.iter().all(|r| is_date(&r[0])), "months are dates");
                assert_eq!(sum(rows, 1), report.income.minor(), "income");
                assert_eq!(sum(rows, 2), report.expense.minor(), "expense");
                assert_eq!(
                    sum(rows, 3),
                    report.income.minor() + report.expense.minor(),
                    "net"
                );
            }
            ReportView::Worth => {
                assert_eq!(count, report.net_worth.len());
                assert!(rows.iter().all(|r| is_date(&r[0])), "dates are dates");
                let last = report.net_worth.last().unwrap();
                let row = rows.last().unwrap();
                assert_eq!(
                    (number(&row[1]), number(&row[2]), number(&row[3])),
                    (
                        last.assets.minor(),
                        last.liabilities.minor(),
                        last.net.minor()
                    )
                );
            }
            ReportView::Trends => {
                assert_eq!(count, report.trends.len());
                assert!(rows.iter().all(|r| is_date(&r[0])), "months are dates");
                let spent: i64 = report.trends.iter().map(|t| t.amount.minor()).sum();
                assert_eq!(sum(rows, 2), spent);
            }
        }
    }
}
