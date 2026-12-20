//! Gate tests: every statement fixture in `tests/fixtures/import/` imports with exactly the
//! hand-counted number of transactions and totals, is recognised as already imported the
//! second time, and undoes cleanly.

use rusqlite::{Connection, params};

use super::ledger::{self, RowStatus};
use super::{DateOrder, Format, ImportOptions};
use crate::database::repo::transactions::tests::{account, category};
use crate::database::repo::{meta, payees, transactions};
use crate::database::test_conn;
use crate::models::{ClearedState, PayeeInput, TransactionFilter};

struct Fixture {
    file: &'static str,
    bytes: &'static [u8],
    currency: &'static str,
    format: Format,
    count: usize,
    /// Sum of money in, in minor units.
    income: i64,
    /// Sum of money out, in minor units (negative).
    expense: i64,
    skipped: usize,
}

macro_rules! fixture {
    ($file:literal, $currency:literal, $format:expr, $count:literal, $income:literal, $expense:literal, $skipped:literal) => {
        Fixture {
            file: $file,
            bytes: include_bytes!(concat!("../../tests/fixtures/import/", $file)),
            currency: $currency,
            format: $format,
            count: $count,
            income: $income,
            expense: $expense,
            skipped: $skipped,
        }
    };
}

/// Counts and totals worked out by hand from each file.
fn fixtures() -> Vec<Fixture> {
    vec![
        // Indian bank CSV: preamble, debit/credit columns, Indian grouping, DD/MM/YY, footer.
        // In 125,000.00 + 312.75; out 456.00 + 5,000.00 + 1,299.50 + 1,299.50.
        fixture!(
            "in-bank.csv",
            "INR",
            Format::Csv,
            6,
            12_531_275,
            -805_500,
            3
        ),
        // German CSV in Windows-1252: `;`, `1.234,56`, DD.MM.YYYY, umlauts and €.
        // In 3,250.00; out 12.50 + 1,234.56 + 4.90.
        fixture!(
            "de-bank-cp1252.csv",
            "EUR",
            Format::Csv,
            4,
            325_000,
            -125_196,
            0
        ),
        // French CSV in UTF-16LE: `;`, `2 450,00` with no-break spaces.
        // In 2,450.00; out 87.40 + 1,100.00 + 2.00.
        fixture!(
            "fr-bank-utf16.csv",
            "EUR",
            Format::Csv,
            4,
            245_000,
            -118_940,
            0
        ),
        // OFX 1.02 (SGML), USD. In 2,500.00; out 45.67 + 1,200.00 + 9.99 + 3.50.
        fixture!("us-bank.ofx", "USD", Format::Ofx, 5, 250_000, -125_916, 0),
        // QFX / OFX 2.2 (XML) card statement, INR. In 500.00; out 1,499.00 + 250.00.
        fixture!("in-card.qfx", "INR", Format::Ofx, 3, 50_000, -174_900, 0),
        // QIF bank section (an investment section is left out). In 2,500.00;
        // out 1,234.56 + 300.00 + 50.00.
        fixture!("quicken.qif", "INR", Format::Qif, 4, 250_000, -158_456, 0),
        // CAMT.053.001.02, EUR. In 2,500.00 + 10.00 (reversed debit); out 1,234.56;
        // one pending entry skipped.
        fixture!(
            "eu-sepa.camt053.xml",
            "EUR",
            Format::Camt053,
            3,
            251_000,
            -123_456,
            1
        ),
        // MT940 with SWIFT envelope, EUR. In 2,500.00; out 12.50 + 1.00.
        fixture!("eu-bank.mt940", "EUR", Format::Mt940, 3, 250_000, -1_350, 0),
    ]
}

fn totals(conn: &Connection, batch: &str) -> (usize, i64, i64) {
    conn.query_row(
        "SELECT count(*),
                coalesce(sum(CASE WHEN amount > 0 THEN amount END), 0),
                coalesce(sum(CASE WHEN amount < 0 THEN amount END), 0)
           FROM transactions WHERE import_batch_id = ?1",
        [batch],
        |r| Ok((r.get::<_, i64>(0)? as usize, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

fn included(preview: &ledger::ImportPreview) -> Vec<usize> {
    preview
        .rows
        .iter()
        .filter(|r| r.include)
        .map(|r| r.index)
        .collect()
}

#[test]
fn every_fixture_imports_exact_counts_and_amounts() {
    for f in fixtures() {
        let mut conn = test_conn();
        let acct = account(&conn, "Statement", f.currency, true);
        let options = ImportOptions::default();

        let preview = ledger::preview(&conn, &acct, f.file, f.bytes, &options)
            .unwrap_or_else(|e| panic!("{}: {e}", f.file));
        assert_eq!(preview.format, f.format, "{}", f.file);
        assert!(!preview.currency_mismatch, "{}", f.file);
        assert_eq!(
            preview.new_count, f.count,
            "{}: {:?}",
            f.file, preview.skipped
        );
        assert_eq!(
            preview.skipped.len(),
            f.skipped,
            "{}: {:?}",
            f.file,
            preview.skipped
        );
        let previewed: i64 = preview.rows.iter().map(|r| r.amount.minor()).sum();
        assert_eq!(previewed, f.income + f.expense, "{}", f.file);

        let result = ledger::commit(
            &mut conn,
            &acct,
            f.file,
            f.bytes,
            &options,
            &included(&preview),
        )
        .unwrap_or_else(|e| panic!("{}: {e}", f.file));
        assert_eq!(result.imported, f.count, "{}", f.file);
        assert_eq!(
            totals(&conn, &result.batch_id),
            (f.count, f.income, f.expense),
            "{}",
            f.file
        );
        assert!(transactions::violations(&conn).unwrap().is_empty());

        // The same file again: everything is already there.
        let again = ledger::preview(&conn, &acct, f.file, f.bytes, &options).unwrap();
        assert_eq!(again.new_count, 0, "{}", f.file);
        assert_eq!(again.duplicate_count, f.count, "{}", f.file);
        assert!(
            ledger::commit(
                &mut conn,
                &acct,
                f.file,
                f.bytes,
                &options,
                &included(&again)
            )
            .is_err(),
            "{}: nothing new to import",
            f.file
        );

        // Undo removes exactly this batch.
        // Confirmed: the QIF marks a record reconciled (the ask is tested below).
        let undo = ledger::undo(&mut conn, &result.batch_id, true).unwrap();
        assert_eq!(undo.deleted as usize, f.count, "{}", f.file);
        assert_eq!(totals(&conn, &result.batch_id), (0, 0, 0), "{}", f.file);
        let batch = &ledger::batches(&conn, Some(&acct)).unwrap()[0];
        assert!(batch.undone_at.is_some());
        assert_eq!(batch.remaining, 0);
        assert!(
            ledger::undo(&mut conn, &result.batch_id, false).is_err(),
            "only once"
        );
        // After an undo the file imports again as new.
        let fresh = ledger::preview(&conn, &acct, f.file, f.bytes, &options).unwrap();
        assert_eq!(fresh.new_count, f.count, "{}", f.file);
    }
}

#[test]
fn imported_text_and_dates_are_exact() {
    let mut conn = test_conn();
    let acct = account(&conn, "Girokonto", "EUR", true);
    let f = include_bytes!("../../tests/fixtures/import/de-bank-cp1252.csv");
    let p = ledger::preview(&conn, &acct, "de.csv", f, &ImportOptions::default()).unwrap();
    assert_eq!(p.encoding, super::Encoding::Windows1252);
    assert_eq!(p.date_order, DateOrder::Dmy);
    assert_eq!(p.rows[0].payee.as_deref(), Some("Bäckerei Müller"));
    assert_eq!(p.rows[0].notes, "Brötchen");
    assert_eq!(p.rows[2].notes, "Strom € Abschlag");
    assert_eq!(p.rows[3].date, "2026-01-31");
    ledger::commit(
        &mut conn,
        &acct,
        "de.csv",
        f,
        &ImportOptions::default(),
        &included(&p),
    )
    .unwrap();
    let list = transactions::list(
        &conn,
        &TransactionFilter {
            account_id: Some(acct.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(list.len(), 4);
    assert!(list.iter().all(|t| t.cleared == ClearedState::Cleared));
    let names: Vec<String> = payees::list(&conn)
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert!(names.contains(&"Bäckerei Müller".to_string()), "{names:?}");

    // MT940 structured details.
    let acct2 = account(&conn, "Rekening", "EUR", true);
    let mt = include_bytes!("../../tests/fixtures/import/eu-bank.mt940");
    let p = ledger::preview(&conn, &acct2, "x.sta", mt, &ImportOptions::default()).unwrap();
    assert_eq!(p.rows[0].payee.as_deref(), Some("EnergieLeverancier BV"));
    assert_eq!(p.rows[0].notes, "Stroom maart klantnr 991");
    assert_eq!(p.rows[1].payee.as_deref(), Some("Werkgever B.V."));
    assert_eq!(p.rows[2].notes, "KOSTEN BETAALPAKKET");
}

#[test]
fn csv_mapping_is_saved_and_reused_per_account() {
    let mut conn = test_conn();
    let acct = account(&conn, "Savings", "INR", true);
    let f = include_bytes!("../../tests/fixtures/import/in-bank.csv");
    assert!(ledger::saved_mapping(&conn, &acct).unwrap().is_none());
    let p = ledger::preview(&conn, &acct, "a.csv", f, &ImportOptions::default()).unwrap();
    ledger::commit(
        &mut conn,
        &acct,
        "a.csv",
        f,
        &ImportOptions::default(),
        &included(&p),
    )
    .unwrap();
    let saved = ledger::saved_mapping(&conn, &acct).unwrap().unwrap();
    assert_eq!(saved.headers[0], "Date");
    assert_eq!(
        (saved.date, saved.debit, saved.credit),
        (Some(0), Some(4), Some(5))
    );
    let again = ledger::preview(&conn, &acct, "a.csv", f, &ImportOptions::default()).unwrap();
    assert_eq!(
        again.csv.unwrap().mapping_source,
        super::csv::MappingSource::Saved
    );
}

#[test]
fn possible_duplicates_and_payee_categories() {
    let mut conn = test_conn();
    let acct = account(&conn, "Card", "INR", true);
    let food = category(&conn, 4);
    payees::create(
        &conn,
        &PayeeInput {
            name: "chai & snacks".into(),
            default_category_id: Some(food.clone()),
        },
    )
    .unwrap();
    // Entered by hand two days after the card's date, same amount.
    let mut manual = transactions::tests::plain(&acct, "2026-02-13", -25_000);
    manual.notes = "tea".into();
    transactions::create(&mut conn, &manual).unwrap();

    let f = include_bytes!("../../tests/fixtures/import/in-card.qfx");
    let p = ledger::preview(&conn, &acct, "c.qfx", f, &ImportOptions::default()).unwrap();
    let chai = p.rows.iter().find(|r| r.amount.minor() == -25_000).unwrap();
    assert_eq!(chai.status, RowStatus::Possible);
    assert_eq!(chai.match_date.as_deref(), Some("2026-02-13"));
    assert!(!chai.include, "left out unless chosen");
    assert_eq!((p.new_count, p.possible_count), (2, 1));

    // The user includes it anyway.
    let mut include = included(&p);
    include.push(chai.index);
    let r = ledger::commit(
        &mut conn,
        &acct,
        "c.qfx",
        f,
        &ImportOptions::default(),
        &include,
    )
    .unwrap();
    assert_eq!(r.imported, 3);
    assert_eq!(
        r.payees_created, 1,
        "Flipkart once; the chai payee already existed"
    );
    let imported_chai: Option<String> = conn
        .query_row(
            "SELECT category_id FROM transactions WHERE import_batch_id = ?1 AND amount = -25000",
            [&r.batch_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        imported_chai,
        Some(food),
        "the payee's usual category is used"
    );
}

#[test]
fn currency_mismatch_is_refused() {
    let mut conn = test_conn();
    let acct = account(&conn, "Rupees", "INR", true);
    let f = include_bytes!("../../tests/fixtures/import/us-bank.ofx");
    let p = ledger::preview(&conn, &acct, "us.ofx", f, &ImportOptions::default()).unwrap();
    assert!(p.currency_mismatch);
    assert!(p.rows.iter().all(|r| !r.include));
    let all: Vec<usize> = (0..p.rows.len()).collect();
    assert!(
        ledger::commit(
            &mut conn,
            &acct,
            "us.ofx",
            f,
            &ImportOptions::default(),
            &all
        )
        .is_err()
    );
    let n: i64 = conn
        .query_row("SELECT count(*) FROM transactions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn undo_asks_before_removing_reconciled_rows() {
    let mut conn = test_conn();
    let acct = account(&conn, "Card", "INR", true);
    let f = include_bytes!("../../tests/fixtures/import/quicken.qif");
    let p = ledger::preview(&conn, &acct, "q.qif", f, &ImportOptions::default()).unwrap();
    let r = ledger::commit(
        &mut conn,
        &acct,
        "q.qif",
        f,
        &ImportOptions::default(),
        &included(&p),
    )
    .unwrap();
    // The QIF marks one record `X` (reconciled).
    let first = ledger::undo(&mut conn, &r.batch_id, false).unwrap();
    assert_eq!(first.needs_confirmation, Some(1));
    assert_eq!(first.deleted, 0);
    assert_eq!(totals(&conn, &r.batch_id).0, 4, "nothing removed yet");
    let second = ledger::undo(&mut conn, &r.batch_id, true).unwrap();
    assert_eq!(second.deleted, 4);
    let actions: Vec<String> = conn
        .prepare("SELECT action FROM audit_log ORDER BY created_at, id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(actions, vec!["import", "import_undone"]);
    let _ = meta::has_user_data(&conn);
}

#[test]
fn identical_lines_without_references_stay_separate() {
    // Two equal coffees on one day: both import, and both are found again next time.
    let mut conn = test_conn();
    let acct = account(&conn, "Cash", "INR", true);
    let csv = b"Date,Payee,Amount\n2026-03-01,Cafe,-120.00\n2026-03-01,Cafe,-120.00\n";
    let p = ledger::preview(&conn, &acct, "c.csv", csv, &ImportOptions::default()).unwrap();
    assert_eq!(p.new_count, 2);
    ledger::commit(
        &mut conn,
        &acct,
        "c.csv",
        csv,
        &ImportOptions::default(),
        &included(&p),
    )
    .unwrap();
    let again = ledger::preview(&conn, &acct, "c.csv", csv, &ImportOptions::default()).unwrap();
    assert_eq!(again.duplicate_count, 2);
    let n: i64 = conn
        .query_row(
            "SELECT count(DISTINCT import_ref) FROM transactions WHERE account_id = ?1",
            params![acct],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 2);
}

#[test]
fn rules_run_on_import() {
    use crate::database::repo::{rules, tags};
    use crate::models::{MatchMode, RuleAction, RuleCondition, RuleInput, TagInput, TextOp};

    let f = fixtures()
        .into_iter()
        .find(|f| f.file == "in-bank.csv")
        .unwrap();
    let mut conn = test_conn();
    let acct = account(&conn, "Statement", f.currency, true);
    let (food, shopping) = (category(&conn, 4), category(&conn, 5));
    let swiggy = payees::create(
        &conn,
        &PayeeInput {
            name: "Swiggy".into(),
            default_category_id: Some(food.clone()),
        },
    )
    .unwrap()
    .id;
    let online = tags::create(
        &conn,
        &TagInput {
            name: "online".into(),
            color: None,
        },
    )
    .unwrap()
    .id;
    let rule = |name: &str, needle: &str, actions: Vec<RuleAction>| RuleInput {
        name: name.into(),
        enabled: true,
        match_mode: MatchMode::All,
        conditions: vec![RuleCondition::Payee {
            op: TextOp::Contains,
            value: needle.into(),
        }],
        actions,
    };
    rules::create(
        &conn,
        &rule(
            "Clean Swiggy",
            "upi-swiggy",
            vec![RuleAction::SetPayee {
                payee_id: swiggy.clone(),
            }],
        ),
    )
    .unwrap();
    rules::create(
        &conn,
        &rule(
            "Amazon",
            "amazon pay",
            vec![
                RuleAction::SetCategory {
                    category_id: shopping.clone(),
                },
                RuleAction::AddTags {
                    tag_ids: vec![online.clone()],
                },
            ],
        ),
    )
    .unwrap();

    let options = ImportOptions::default();
    let preview = ledger::preview(&conn, &acct, f.file, f.bytes, &options).unwrap();
    let first = &preview.rows[0];
    assert_eq!(first.rule_payee_id.as_deref(), Some(swiggy.as_str()));
    assert_eq!(first.rule_names, ["Clean Swiggy"]);
    let amazon: Vec<_> = preview
        .rows
        .iter()
        .filter(|r| !r.rule_tag_ids.is_empty())
        .collect();
    assert_eq!(amazon.len(), 2);
    assert_eq!(
        amazon[0].rule_category_id.as_deref(),
        Some(shopping.as_str())
    );
    assert!(
        preview
            .rows
            .iter()
            .filter(|r| r.rule_names.is_empty())
            .count()
            == 3
    );

    let result = ledger::commit(
        &mut conn,
        &acct,
        f.file,
        f.bytes,
        &options,
        &included(&preview),
    )
    .unwrap();
    assert_eq!(result.imported, 6);
    assert_eq!(result.rules_applied, 3);
    assert_eq!(
        totals(&conn, &result.batch_id),
        (f.count, f.income, f.expense),
        "amounts unchanged"
    );
    let rows = transactions::list_all(
        &conn,
        &TransactionFilter {
            import_batch_id: Some(result.batch_id.clone()),
            ..TransactionFilter::default()
        },
    )
    .unwrap();
    let swiggy_row = rows.iter().find(|t| t.amount.minor() == -45_600).unwrap();
    assert_eq!(swiggy_row.payee_id.as_deref(), Some(swiggy.as_str()));
    assert_eq!(
        swiggy_row.category_id.as_deref(),
        Some(food.as_str()),
        "the payee's usual category"
    );
    let tagged: Vec<_> = rows
        .iter()
        .filter(|t| t.tag_ids == [online.clone()])
        .collect();
    assert_eq!(tagged.len(), 2);
    assert!(
        tagged
            .iter()
            .all(|t| t.category_id.as_deref() == Some(shopping.as_str()))
    );
    let raw_payee: i64 = conn
        .query_row(
            "SELECT count(*) FROM payees WHERE name LIKE 'UPI-SWIGGY%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(raw_payee, 0, "the bank text did not become a payee");
    assert!(transactions::violations(&conn).unwrap().is_empty());
}

#[test]
fn every_fixture_keeps_exact_totals_with_rules_on() {
    use crate::database::repo::{rules, tags};
    use crate::models::{MatchMode, RuleAction, RuleCondition, RuleInput, TagInput, TextOp};

    for f in fixtures() {
        let mut conn = test_conn();
        let acct = account(&conn, "Statement", f.currency, true);
        let any = tags::create(
            &conn,
            &TagInput {
                name: "seen".into(),
                color: None,
            },
        )
        .unwrap()
        .id;
        rules::create(
            &conn,
            &RuleInput {
                name: "Everything".into(),
                enabled: true,
                match_mode: MatchMode::Any,
                conditions: vec![
                    RuleCondition::Payee {
                        op: TextOp::Contains,
                        value: "e".into(),
                    },
                    RuleCondition::Notes {
                        op: TextOp::Contains,
                        value: "e".into(),
                    },
                ],
                actions: vec![RuleAction::AddTags { tag_ids: vec![any] }],
            },
        )
        .unwrap();
        let options = ImportOptions::default();
        let preview = ledger::preview(&conn, &acct, f.file, f.bytes, &options).unwrap();
        let result = ledger::commit(
            &mut conn,
            &acct,
            f.file,
            f.bytes,
            &options,
            &included(&preview),
        )
        .unwrap();
        assert_eq!(
            totals(&conn, &result.batch_id),
            (f.count, f.income, f.expense),
            "{}",
            f.file
        );
        assert!(result.rules_applied > 0, "{}", f.file);
        assert!(
            transactions::violations(&conn).unwrap().is_empty(),
            "{}",
            f.file
        );
    }
}

/// A category whose name no other group uses: its group and its own name.
fn unique_category(conn: &Connection) -> (String, String, String) {
    let tree = crate::database::repo::categories::tree(conn).unwrap();
    let all: Vec<(String, String, String)> = tree
        .iter()
        .flat_map(|g| {
            g.categories
                .iter()
                .map(move |c| (c.id.clone(), g.name.clone(), c.name.clone()))
        })
        .collect();
    all.iter()
        .find(|(_, _, name)| {
            all.iter()
                .filter(|(_, _, n)| n.eq_ignore_ascii_case(name))
                .count()
                == 1
        })
        .cloned()
        .unwrap()
}

#[test]
fn categories_tags_and_cleared_come_from_the_file() {
    let mut conn = test_conn();
    let acct = account(&conn, "Wallet", "INR", true);
    let (cat, group, name) = unique_category(&conn);
    let home = crate::database::repo::tags::create(
        &conn,
        &crate::models::TagInput {
            name: "Home".into(),
            color: None,
        },
    )
    .unwrap()
    .id;
    let file = format!(
        "Date,Payee,Category,Amount,Tags,Cleared\n\
         2026-03-01,Shop,{group}: {name},-10.00,home;Unknown tag,no\n\
         2026-03-02,Cafe,{lower},-5.00,,yes\n\
         2026-03-03,Bus,No such category,-2.00,,\n",
        lower = name.to_lowercase()
    );
    let p = ledger::preview(
        &conn,
        &acct,
        "t.csv",
        file.as_bytes(),
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(p.unknown_categories, vec!["No such category"]);
    assert_eq!(p.unknown_tags, vec!["Unknown tag"]);
    assert_eq!(p.rows[0].category_id.as_deref(), Some(cat.as_str()));
    assert_eq!(p.rows[0].tag_ids, vec![home.clone()]);
    assert_eq!(p.rows[1].category_id.as_deref(), Some(cat.as_str()));
    assert_eq!(p.rows[2].category_id, None);

    let r = ledger::commit(
        &mut conn,
        &acct,
        "t.csv",
        file.as_bytes(),
        &ImportOptions::default(),
        &included(&p),
    )
    .unwrap();
    assert_eq!(r.imported, 3);
    let saved: Vec<(i64, Option<String>, String, i64)> = conn
        .prepare(
            "SELECT t.amount, t.category_id, t.cleared,
                    (SELECT count(*) FROM transaction_tags g WHERE g.transaction_id = t.id)
               FROM transactions t WHERE t.import_batch_id = ?1 ORDER BY t.date",
        )
        .unwrap()
        .query_map([&r.batch_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        saved,
        vec![
            (-1_000, Some(cat.clone()), "uncleared".to_string(), 1),
            (-500, Some(cat.clone()), "cleared".to_string(), 0),
            (-200, None, "cleared".to_string(), 0),
        ]
    );
    assert!(transactions::violations(&conn).unwrap().is_empty());
}

#[test]
fn a_cuneva_export_imports_into_its_account_once() {
    let mut conn = test_conn();
    let main = account(&conn, "Main", "INR", true);
    let other = account(&conn, "Other", "INR", true);
    let (cat, _, _) = unique_category(&conn);
    let shop = payees::create(
        &conn,
        &PayeeInput {
            name: "Shop".into(),
            default_category_id: None,
        },
    )
    .unwrap()
    .id;
    let mut a = transactions::tests::plain(&main, "2026-03-01", -1_250);
    a.payee_id = Some(shop.clone());
    a.category_id = Some(cat.clone());
    a.notes = "-Bonus".into();
    a.cleared = ClearedState::Cleared;
    transactions::create(&mut conn, &a).unwrap();
    transactions::create(
        &mut conn,
        &transactions::tests::plain(&main, "2026-03-05", 9_900),
    )
    .unwrap();
    transactions::create(
        &mut conn,
        &transactions::tests::plain(&other, "2026-03-02", -700),
    )
    .unwrap();
    transactions::create_transfer(
        &mut conn,
        &transactions::tests::transfer(&main, &other, 5_000),
    )
    .unwrap();
    let mut split = transactions::tests::plain(&main, "2026-03-04", -3_000);
    split.splits = vec![
        crate::models::SplitInput {
            amount: transactions::tests::m(-1_000),
            category_id: Some(cat.clone()),
            payee_id: None,
            notes: String::new(),
        },
        crate::models::SplitInput {
            amount: transactions::tests::m(-2_000),
            category_id: None,
            payee_id: None,
            notes: String::new(),
        },
    ];
    transactions::create(&mut conn, &split).unwrap();
    let (csv, _) = crate::export::export(
        &conn,
        crate::export::ExportFormat::Csv,
        &TransactionFilter::default(),
    )
    .unwrap();

    // A fresh device with the same account name and the default categories.
    let mut fresh = test_conn();
    let target = account(&fresh, "main", "INR", true);
    let p = ledger::preview(&fresh, &target, "x.csv", &csv, &ImportOptions::default()).unwrap();
    assert_eq!(
        p.new_count, 2,
        "the two plain Main rows; not Other's, the transfer or the split"
    );
    let reasons: Vec<&str> = p.skipped.iter().map(|s| s.reason.as_str()).collect();
    assert_eq!(
        reasons
            .iter()
            .filter(|r| r.starts_with("a transfer"))
            .count(),
        2
    );
    assert_eq!(
        reasons
            .iter()
            .filter(|r| r.starts_with("part of a split"))
            .count(),
        2
    );
    assert_eq!(
        reasons
            .iter()
            .filter(|r| r.contains("“Other”, not this one"))
            .count(),
        1
    );
    let bonus = p.rows.iter().find(|r| r.amount.minor() == -1_250).unwrap();
    assert_eq!(
        bonus.notes, "-Bonus",
        "the export's formula guard is undone"
    );
    // Ids differ between devices; the category is found by its name.
    let (fresh_cat, _, _) = unique_category(&fresh);
    assert_eq!(bonus.category_id.as_deref(), Some(fresh_cat.as_str()));
    ledger::commit(
        &mut fresh,
        &target,
        "x.csv",
        &csv,
        &ImportOptions::default(),
        &included(&p),
    )
    .unwrap();
    let again = ledger::preview(&fresh, &target, "x.csv", &csv, &ImportOptions::default()).unwrap();
    assert_eq!((again.new_count, again.duplicate_count), (0, 2));
}
