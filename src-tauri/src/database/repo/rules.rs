//! Ordered auto-categorization rules. Conditions and actions are typed and stored as JSON.
//! The matching itself is in [`crate::services::rules`]; this module loads the rules, runs
//! them on new transactions, and previews or applies one rule to past transactions.

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, Row, params};
use serde::Serialize;

use super::{NOW, clean_name, count, expect_changed, in_tx, meta, optional, payees};
use crate::error::{AppError, AppResult};
use crate::ids::{check_date, check_id, new_id};
use crate::models::{MatchMode, Rule, RuleAction, RuleCondition, RuleInput, TransactionInput};
use crate::money::Money;
use crate::services::rules::{self as engine, Current, Mode, Outcome, Subject};

pub const MAX_CONDITIONS: usize = 20;
pub const MAX_ACTIONS: usize = 10;

fn json_error(column: usize, e: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(e))
}

fn rule_row(r: &Row<'_>) -> rusqlite::Result<Rule> {
    let mode: String = r.get(4)?;
    let conditions: String = r.get(5)?;
    let actions: String = r.get(6)?;
    Ok(Rule {
        id: r.get(0)?,
        name: r.get(1)?,
        position: r.get(2)?,
        enabled: r.get(3)?,
        match_mode: if mode == "any" {
            MatchMode::Any
        } else {
            MatchMode::All
        },
        conditions: serde_json::from_str(&conditions).map_err(|e| json_error(5, e))?,
        actions: serde_json::from_str(&actions).map_err(|e| json_error(6, e))?,
    })
}

const COLUMNS: &str = "id, name, position, enabled, match_mode, conditions, actions";

pub fn list(conn: &Connection) -> AppResult<Vec<Rule>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM rules ORDER BY position, id"
    ))?;
    let rows = stmt.query_map([], rule_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Rule> {
    optional(conn.query_row(
        &format!("SELECT {COLUMNS} FROM rules WHERE id = ?1"),
        [id],
        rule_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("rule {id}")))
}

fn must_exist(conn: &Connection, sql: &str, id: &str, what: &str) -> AppResult<()> {
    check_id(id, what)?;
    if count(conn, sql, id)? == 0 {
        return Err(AppError::Invalid(format!(
            "the rule refers to a {what} that does not exist"
        )));
    }
    Ok(())
}

/// Check a rule and serialize its conditions and actions.
fn validate(conn: &Connection, input: &RuleInput) -> AppResult<(String, String, String)> {
    let name = clean_name(&input.name, "rule name", 100)?;
    if input.conditions.is_empty() || input.conditions.len() > MAX_CONDITIONS {
        return Err(AppError::Invalid(format!(
            "a rule needs 1–{MAX_CONDITIONS} conditions"
        )));
    }
    if input.actions.is_empty() || input.actions.len() > MAX_ACTIONS {
        return Err(AppError::Invalid(format!(
            "a rule needs 1–{MAX_ACTIONS} actions"
        )));
    }
    for condition in &input.conditions {
        match condition {
            RuleCondition::Payee { value, .. } | RuleCondition::Notes { value, .. } => {
                let len = value.trim().chars().count();
                if len == 0 || len > 200 {
                    return Err(AppError::Invalid(
                        "match text must be 1–200 characters".into(),
                    ));
                }
            }
            RuleCondition::Amount {
                value, direction, ..
            } => {
                if direction.is_some() && value.is_negative() {
                    return Err(AppError::Invalid(
                        "enter the amount without a sign; choose money out or money in".into(),
                    ));
                }
            }
            RuleCondition::Account { account_id } => must_exist(
                conn,
                "SELECT count(*) FROM accounts WHERE id = ?1",
                account_id,
                "account",
            )?,
        }
    }
    for action in &input.actions {
        match action {
            RuleAction::SetCategory { category_id } => must_exist(
                conn,
                "SELECT count(*) FROM categories WHERE id = ?1",
                category_id,
                "category",
            )?,
            RuleAction::SetPayee { payee_id } => must_exist(
                conn,
                "SELECT count(*) FROM payees WHERE id = ?1",
                payee_id,
                "payee",
            )?,
            RuleAction::AddTags { tag_ids } => {
                if tag_ids.is_empty() {
                    return Err(AppError::Invalid("choose at least one tag".into()));
                }
                for tag_id in tag_ids {
                    must_exist(
                        conn,
                        "SELECT count(*) FROM tags WHERE id = ?1",
                        tag_id,
                        "tag",
                    )?;
                }
            }
        }
    }
    let conditions =
        serde_json::to_string(&input.conditions).map_err(|e| AppError::Invalid(e.to_string()))?;
    let actions =
        serde_json::to_string(&input.actions).map_err(|e| AppError::Invalid(e.to_string()))?;
    Ok((name, conditions, actions))
}

/// Add a rule at the end of the list.
pub fn create(conn: &Connection, input: &RuleInput) -> AppResult<Rule> {
    let (name, conditions, actions) = validate(conn, input)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO rules (id, name, position, enabled, match_mode, conditions, actions)
         VALUES (?1, ?2, (SELECT coalesce(max(position), -1) + 1 FROM rules), ?3, ?4, ?5, ?6)",
        params![
            id,
            name,
            input.enabled,
            input.match_mode.as_str(),
            conditions,
            actions
        ],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, input: &RuleInput) -> AppResult<Rule> {
    check_id(id, "rule")?;
    let (name, conditions, actions) = validate(conn, input)?;
    let changed = conn.execute(
        &format!(
            "UPDATE rules SET name = ?2, enabled = ?3, match_mode = ?4, conditions = ?5,
                    actions = ?6, updated_at = {NOW}
              WHERE id = ?1"
        ),
        params![
            id,
            name,
            input.enabled,
            input.match_mode.as_str(),
            conditions,
            actions
        ],
    )?;
    expect_changed(changed, "rule", id)?;
    get(conn, id)
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "rule")?;
    let changed = conn.execute("DELETE FROM rules WHERE id = ?1", [id])?;
    expect_changed(changed, "rule", id)
}

/// Put the rules in the given order. `ids` must list every rule exactly once.
pub fn reorder(conn: &mut Connection, ids: &[String]) -> AppResult<Vec<Rule>> {
    in_tx(conn, |tx| {
        let mut current: Vec<String> = list(tx)?.into_iter().map(|r| r.id).collect();
        let mut given = ids.to_vec();
        current.sort();
        given.sort();
        if current != given {
            return Err(AppError::Invalid(
                "the new order must list every rule exactly once".into(),
            ));
        }
        for (position, id) in ids.iter().enumerate() {
            tx.execute(
                &format!("UPDATE rules SET position = ?2, updated_at = {NOW} WHERE id = ?1"),
                params![id, position as i64],
            )?;
        }
        list(tx)
    })
}

// ----------------------------------------------------------------------- running rules

fn payee_names(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT id, name FROM payees")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The enabled rules in order, with the payee names the second step matches against.
pub struct Engine {
    rules: Vec<Rule>,
    names: HashMap<String, String>,
}

impl Engine {
    pub fn load(conn: &Connection) -> AppResult<Engine> {
        let rules: Vec<Rule> = list(conn)?.into_iter().filter(|r| r.enabled).collect();
        let names = if rules.is_empty() {
            HashMap::new()
        } else {
            payee_names(conn)?
        };
        Ok(Engine { rules, names })
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn payee_name(&self, id: &str) -> Option<String> {
        self.names.get(id).cloned()
    }

    pub fn run(
        &self,
        subject: &Subject,
        current: &Current,
        mode: Mode,
        can_categorize: bool,
    ) -> Outcome {
        engine::run(&self.rules, subject, current, mode, can_categorize, &|id| {
            self.payee_name(id)
        })
    }

    pub fn rule_name(&self, id: &str) -> Option<&str> {
        self.rules
            .iter()
            .find(|r| r.id == id)
            .map(|r| r.name.as_str())
    }
}

/// Run the rules on a transaction about to be created by hand or by a schedule. Rules only
/// fill an empty payee or category and add tags; when a rule sets the payee and the category
/// is still empty, the payee's usual category fills it. Returns the rules that changed it.
pub fn fill_input(conn: &Connection, input: &mut TransactionInput) -> AppResult<Vec<String>> {
    let engine = Engine::load(conn)?;
    if engine.is_empty() {
        return Ok(Vec::new());
    }
    let subject = Subject {
        payee_texts: input
            .payee_id
            .as_deref()
            .and_then(|id| engine.payee_name(id))
            .into_iter()
            .collect(),
        notes: input.notes.clone(),
        amount: input.amount.minor(),
        account_id: input.account_id.clone(),
    };
    let current = Current {
        payee_id: input.payee_id.clone(),
        category_id: input.category_id.clone(),
        tag_ids: input.tag_ids.clone(),
    };
    let can_categorize = input.splits.is_empty();
    let out = engine.run(&subject, &current, Mode::FillEmpty, can_categorize);
    if let Some(payee_id) = &out.payee_id {
        input.payee_id = Some(payee_id.clone());
    }
    if let Some(category_id) = &out.category_id {
        input.category_id = Some(category_id.clone());
    } else if can_categorize && input.category_id.is_none() && out.payee_id.is_some() {
        input.category_id = payees::usual_category(conn, input.payee_id.as_deref().unwrap_or(""))?;
    }
    input.tag_ids.extend(out.tag_ids.iter().cloned());
    Ok(out.rule_ids)
}

/// One past transaction a rule would change.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleChange {
    pub transaction_id: String,
    pub account_id: String,
    pub date: String,
    pub amount: Money,
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub new_payee_id: Option<String>,
    pub new_category_id: Option<String>,
    pub added_tag_ids: Vec<String>,
}

/// What applying a rule to past transactions would do.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RulePreview {
    /// Past transactions the rule's conditions match.
    pub matched: u32,
    /// Of those, the ones it would change.
    pub changed: u32,
    /// Matched but left alone: reconciled.
    pub skipped_reconciled: u32,
    /// Matched but left alone: transfers and split transactions.
    pub skipped_other: u32,
    /// Matched transactions where an earlier rule would take the same field first. When this
    /// equals `matched`, the rule never fires on new transactions like these.
    pub shadowed: u32,
    /// Budget months (`YYYY-MM`) the changes fall in, oldest first.
    pub months: Vec<String>,
    /// The first changes, oldest first (at most [`PREVIEW_ROWS`]).
    pub changes: Vec<RuleChange>,
}

pub const PREVIEW_ROWS: usize = 100;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleApplyResult {
    pub changed: u32,
    /// The safety backup made first, when anything changed.
    pub safety_backup: Option<String>,
}

struct Candidate {
    id: String,
    account_id: String,
    date: String,
    amount: Money,
    payee_id: Option<String>,
    payee_name: Option<String>,
    category_id: Option<String>,
    notes: String,
    reconciled: bool,
    other: bool,
}

fn candidates(conn: &Connection, from_date: Option<&str>) -> AppResult<Vec<Candidate>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.account_id, t.date, t.amount, t.payee_id, p.name, t.category_id, t.notes,
                t.cleared = 'reconciled', t.transfer_id IS NOT NULL OR t.is_parent = 1
           FROM transactions t LEFT JOIN payees p ON p.id = t.payee_id
          WHERE t.parent_id IS NULL AND (?1 IS NULL OR t.date >= ?1)
          ORDER BY t.date, t.id",
    )?;
    let rows = stmt.query_map([from_date], |r| {
        Ok(Candidate {
            id: r.get(0)?,
            account_id: r.get(1)?,
            date: r.get(2)?,
            amount: r.get(3)?,
            payee_id: r.get(4)?,
            payee_name: r.get(5)?,
            category_id: r.get(6)?,
            notes: r.get(7)?,
            reconciled: r.get(8)?,
            other: r.get(9)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn tags_of(conn: &Connection, transaction_id: &str) -> AppResult<Vec<String>> {
    let mut stmt =
        conn.prepare_cached("SELECT tag_id FROM transaction_tags WHERE transaction_id = ?1")?;
    let rows = stmt.query_map([transaction_id], |r| r.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Work out what one rule would do to past transactions from `from_date` on. `rule_id` is the
/// saved rule being edited, if any (so earlier rules can be found); `input` is the rule as it
/// is now in the editor.
pub fn preview(
    conn: &Connection,
    rule_id: Option<&str>,
    input: &RuleInput,
    from_date: Option<&str>,
    mode: Mode,
) -> AppResult<RulePreview> {
    let (name, _, _) = validate(conn, input)?;
    if let Some(date) = from_date {
        check_date(date, "from date")?;
    }
    let all = list(conn)?;
    let position = match rule_id {
        Some(id) => {
            check_id(id, "rule")?;
            all.iter()
                .find(|r| r.id == id)
                .map(|r| r.position)
                .ok_or_else(|| AppError::NotFound(format!("rule {id}")))?
        }
        None => i64::MAX,
    };
    let rule = Rule {
        id: rule_id.unwrap_or("preview").to_string(),
        name,
        position,
        enabled: true,
        match_mode: input.match_mode,
        conditions: input.conditions.clone(),
        actions: input.actions.clone(),
    };
    let earlier: Vec<Rule> = all
        .into_iter()
        .filter(|r| r.enabled && r.position < position && Some(r.id.as_str()) != rule_id)
        .collect();
    let names = payee_names(conn)?;
    let name_of = |id: &str| names.get(id).cloned();
    let sets_payee = rule
        .actions
        .iter()
        .any(|a| matches!(a, RuleAction::SetPayee { .. }));
    let sets_category = rule
        .actions
        .iter()
        .any(|a| matches!(a, RuleAction::SetCategory { .. }));

    let mut out = RulePreview {
        matched: 0,
        changed: 0,
        skipped_reconciled: 0,
        skipped_other: 0,
        shadowed: 0,
        months: Vec::new(),
        changes: Vec::new(),
    };
    let mut months = BTreeSet::new();
    for c in candidates(conn, from_date)? {
        let subject = Subject {
            payee_texts: c.payee_name.clone().into_iter().collect(),
            notes: c.notes.clone(),
            amount: c.amount.minor(),
            account_id: c.account_id.clone(),
        };
        if !engine::rule_matches(&rule, &subject) {
            continue;
        }
        out.matched += 1;
        let current = Current {
            payee_id: c.payee_id.clone(),
            category_id: c.category_id.clone(),
            tag_ids: Vec::new(),
        };
        let first = engine::run(
            &earlier,
            &subject,
            &Current::default(),
            Mode::FillEmpty,
            true,
            &name_of,
        );
        if (sets_payee && first.payee_id.is_some())
            || (sets_category && first.category_id.is_some())
        {
            out.shadowed += 1;
        }
        if c.reconciled {
            out.skipped_reconciled += 1;
            continue;
        }
        if c.other {
            out.skipped_other += 1;
            continue;
        }
        let current = Current {
            tag_ids: tags_of(conn, &c.id)?,
            ..current
        };
        let change = engine::run(
            std::slice::from_ref(&rule),
            &subject,
            &current,
            mode,
            true,
            &name_of,
        );
        if change.is_empty() {
            continue;
        }
        out.changed += 1;
        months.insert(c.date[..7].to_string());
        if out.changes.len() < PREVIEW_ROWS {
            out.changes.push(RuleChange {
                transaction_id: c.id,
                account_id: c.account_id,
                date: c.date,
                amount: c.amount,
                payee_id: c.payee_id,
                category_id: c.category_id,
                new_payee_id: change.payee_id,
                new_category_id: change.category_id,
                added_tag_ids: change.tag_ids,
            });
        }
    }
    out.months = months.into_iter().collect();
    Ok(out)
}

/// Apply a saved rule to past transactions from `from_date` on, in one SQL transaction.
/// Reconciled rows, transfers and splits are never changed. Returns how many changed.
pub fn apply(
    conn: &mut Connection,
    rule_id: &str,
    from_date: Option<&str>,
    mode: Mode,
) -> AppResult<u32> {
    check_id(rule_id, "rule")?;
    in_tx(conn, |tx| {
        if let Some(date) = from_date {
            check_date(date, "from date")?;
        }
        // Applying by hand works for a switched-off rule too.
        let rule = Rule {
            enabled: true,
            ..get(tx, rule_id)?
        };
        let mut changed = 0u32;
        let names = payee_names(tx)?;
        let name_of = |id: &str| names.get(id).cloned();
        let mut update = tx.prepare_cached(&format!(
            "UPDATE transactions SET payee_id = coalesce(?2, payee_id),
                    category_id = coalesce(?3, category_id), updated_at = {NOW}
              WHERE id = ?1 AND cleared <> 'reconciled' AND transfer_id IS NULL
                AND is_parent = 0 AND parent_id IS NULL"
        ))?;
        let mut tag = tx.prepare_cached(
            "INSERT OR IGNORE INTO transaction_tags (transaction_id, tag_id) VALUES (?1, ?2)",
        )?;
        for c in candidates(tx, from_date)? {
            if c.reconciled || c.other {
                continue;
            }
            let subject = Subject {
                payee_texts: c.payee_name.clone().into_iter().collect(),
                notes: c.notes.clone(),
                amount: c.amount.minor(),
                account_id: c.account_id.clone(),
            };
            let current = Current {
                payee_id: c.payee_id.clone(),
                category_id: c.category_id.clone(),
                tag_ids: tags_of(tx, &c.id)?,
            };
            let out = engine::run(
                std::slice::from_ref(&rule),
                &subject,
                &current,
                mode,
                true,
                &name_of,
            );
            if out.is_empty() {
                continue;
            }
            update.execute(params![c.id, out.payee_id, out.category_id])?;
            for tag_id in &out.tag_ids {
                tag.execute(params![c.id, tag_id])?;
            }
            changed += 1;
        }
        if changed == 0 {
            return Ok(0);
        }
        meta::audit(
            tx,
            "rule_applied",
            &format!(
                "“{}” changed {changed} past transaction(s){}",
                rule.name,
                from_date.map(|d| format!(" from {d}")).unwrap_or_default()
            ),
        )?;
        Ok(changed)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::repo::transactions::tests::{category, m};
    use crate::database::test_conn;
    use crate::models::{AmountOp, TextOp};

    fn input(name: &str, category_id: &str) -> RuleInput {
        RuleInput {
            name: name.into(),
            enabled: true,
            match_mode: MatchMode::All,
            conditions: vec![
                RuleCondition::Payee {
                    op: TextOp::Contains,
                    value: "swiggy".into(),
                },
                RuleCondition::Amount {
                    op: AmountOp::Lt,
                    value: m(0),
                    direction: None,
                },
            ],
            actions: vec![RuleAction::SetCategory {
                category_id: category_id.into(),
            }],
        }
    }

    #[test]
    fn crud_order_and_json_round_trip() {
        let mut conn = test_conn();
        let food = category(&conn, 4);
        let a = create(&conn, &input("A", &food)).unwrap();
        let b = create(&conn, &input("B", &food)).unwrap();
        let c = create(&conn, &input("C", &food)).unwrap();
        assert_eq!((a.position, b.position, c.position), (0, 1, 2));
        assert_eq!(
            a.conditions,
            input("A", &food).conditions,
            "typed JSON round-trips"
        );

        let order = reorder(&mut conn, &[c.id.clone(), a.id.clone(), b.id.clone()]).unwrap();
        assert_eq!(
            order.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["C", "A", "B"]
        );
        assert!(
            reorder(&mut conn, &[c.id.clone(), a.id.clone()]).is_err(),
            "missing one"
        );
        assert!(reorder(&mut conn, &[c.id.clone(), a.id.clone(), a.id.clone()]).is_err());

        let mut changed = input("A2", &food);
        changed.match_mode = MatchMode::Any;
        changed.enabled = false;
        let a2 = update(&conn, &a.id, &changed).unwrap();
        assert_eq!(
            (a2.name.as_str(), a2.match_mode, a2.enabled),
            ("A2", MatchMode::Any, false)
        );
        delete(&conn, &b.id).unwrap();
        assert_eq!(list(&conn).unwrap().len(), 2);
    }

    #[test]
    fn rejects_invalid_rules() {
        let conn = test_conn();
        let food = category(&conn, 4);
        let mut bad = input("x", &food);
        bad.conditions.clear();
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        let mut bad = input("x", &food);
        bad.actions.clear();
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        assert!(
            matches!(
                create(&conn, &input("x", &new_id())),
                Err(AppError::Invalid(_))
            ),
            "unknown category"
        );
        let mut bad = input("x", &food);
        bad.conditions = vec![RuleCondition::Notes {
            op: TextOp::Is,
            value: "  ".into(),
        }];
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
        // Unknown fields and actions are refused when decoding from the frontend.
        assert!(serde_json::from_str::<RuleCondition>(r#"{"field":"sql","value":"x"}"#).is_err());
        assert!(
            serde_json::from_str::<RuleAction>(
                r#"{"action":"setCategory","categoryId":"a","x":1}"#
            )
            .is_err()
        );
        let ok: RuleCondition =
            serde_json::from_str(r#"{"field":"amount","op":"gte","value":-500}"#).unwrap();
        assert_eq!(
            ok,
            RuleCondition::Amount {
                op: AmountOp::Gte,
                value: m(-500),
                direction: None,
            }
        );
        // The schema refuses non-array JSON.
        assert!(conn.execute(
            "INSERT INTO rules (id, name, position, conditions, actions) VALUES (?1, 'x', 0, '{}', '[]')",
            [new_id()],
        ).is_err());
    }
}

#[cfg(test)]
mod apply_tests {
    use super::*;
    use crate::database::repo::transactions::tests::{account, category, m, plain, transfer};
    use crate::database::repo::{payees, tags, transactions};
    use crate::database::test_conn;
    use crate::models::{AmountDirection, AmountOp, PayeeInput, SplitInput, TagInput, TextOp};

    fn payee(conn: &Connection, name: &str, default_category: Option<&str>) -> String {
        payees::create(
            conn,
            &PayeeInput {
                name: name.into(),
                default_category_id: default_category.map(str::to_string),
            },
        )
        .unwrap()
        .id
    }

    fn tag(conn: &Connection, name: &str) -> String {
        tags::create(
            conn,
            &TagInput {
                name: name.into(),
                color: None,
            },
        )
        .unwrap()
        .id
    }

    fn rule_input(
        name: &str,
        conditions: Vec<RuleCondition>,
        actions: Vec<RuleAction>,
    ) -> RuleInput {
        RuleInput {
            name: name.into(),
            enabled: true,
            match_mode: MatchMode::All,
            conditions,
            actions,
        }
    }

    fn payee_contains(value: &str) -> RuleCondition {
        RuleCondition::Payee {
            op: TextOp::Contains,
            value: value.into(),
        }
    }

    fn with_payee(account_id: &str, date: &str, amount: i64, payee_id: &str) -> TransactionInput {
        TransactionInput {
            payee_id: Some(payee_id.into()),
            ..plain(account_id, date, amount)
        }
    }

    fn category_of(conn: &Connection, id: &str) -> Option<String> {
        transactions::get(conn, id).unwrap().category_id
    }

    #[test]
    fn manual_entry_fills_only_empty_fields() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let (food, travel) = (category(&conn, 4), category(&conn, 5));
        let swiggy = payee(&conn, "Swiggy", None);
        let work = tag(&conn, "work");
        create(
            &conn,
            &rule_input(
                "Food",
                vec![payee_contains("swig")],
                vec![
                    RuleAction::SetCategory {
                        category_id: food.clone(),
                    },
                    RuleAction::AddTags {
                        tag_ids: vec![work.clone()],
                    },
                ],
            ),
        )
        .unwrap();

        let mut input = with_payee(&bank, "2026-12-01", -45_000, &swiggy);
        let fired = fill_input(&conn, &mut input).unwrap();
        assert_eq!(fired.len(), 1);
        assert_eq!(input.category_id.as_deref(), Some(food.as_str()));
        assert_eq!(input.tag_ids, std::slice::from_ref(&work));
        let t = transactions::create(&mut conn, &input).unwrap();
        assert_eq!(t.tag_ids, std::slice::from_ref(&work));

        // A category the user chose stays.
        let mut chosen = with_payee(&bank, "2026-12-01", -45_000, &swiggy);
        chosen.category_id = Some(travel.clone());
        fill_input(&conn, &mut chosen).unwrap();
        assert_eq!(chosen.category_id.as_deref(), Some(travel.as_str()));
        assert_eq!(
            chosen.tag_ids,
            std::slice::from_ref(&work),
            "tags are still added"
        );

        // A split takes no category from rules.
        let mut split = with_payee(&bank, "2026-12-01", -45_000, &swiggy);
        split.splits = vec![
            SplitInput {
                amount: m(-20_000),
                category_id: None,
                payee_id: None,
                notes: String::new(),
            },
            SplitInput {
                amount: m(-25_000),
                category_id: None,
                payee_id: None,
                notes: String::new(),
            },
        ];
        fill_input(&conn, &mut split).unwrap();
        assert_eq!(split.category_id, None);
    }

    #[test]
    fn payee_rule_then_usual_category() {
        let conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let food = category(&conn, 4);
        let zomato = payee(&conn, "Zomato", Some(&food));
        create(
            &conn,
            &rule_input(
                "Clean",
                vec![RuleCondition::Notes {
                    op: TextOp::StartsWith,
                    value: "upi/zmt".into(),
                }],
                vec![RuleAction::SetPayee {
                    payee_id: zomato.clone(),
                }],
            ),
        )
        .unwrap();
        let mut input = plain(&bank, "2026-12-01", -10_000);
        input.notes = "UPI/ZMT/4471882".into();
        fill_input(&conn, &mut input).unwrap();
        assert_eq!(input.payee_id.as_deref(), Some(zomato.as_str()));
        assert_eq!(
            input.category_id.as_deref(),
            Some(food.as_str()),
            "the payee's usual category fills the rest"
        );
    }

    #[test]
    fn signed_amount_needs_no_sign_with_a_direction() {
        let conn = test_conn();
        let food = category(&conn, 4);
        let bad = rule_input(
            "x",
            vec![RuleCondition::Amount {
                op: AmountOp::Gt,
                value: m(-500),
                direction: Some(AmountDirection::Expense),
            }],
            vec![RuleAction::SetCategory { category_id: food }],
        );
        assert!(matches!(create(&conn, &bad), Err(AppError::Invalid(_))));
    }

    #[test]
    fn preview_and_apply_to_past_transactions() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let savings = account(&conn, "Savings", "INR", true);
        let (food, other) = (category(&conn, 4), category(&conn, 6));
        let swiggy = payee(&conn, "Swiggy", None);
        let rule = create(
            &conn,
            &rule_input(
                "Food",
                vec![payee_contains("swiggy")],
                vec![RuleAction::SetCategory {
                    category_id: food.clone(),
                }],
            ),
        )
        .unwrap();
        let empty_nov = transactions::create(
            &mut conn,
            &with_payee(&bank, "2026-11-03", -10_000, &swiggy),
        )
        .unwrap();
        let empty_dec = transactions::create(
            &mut conn,
            &with_payee(&bank, "2026-12-03", -20_000, &swiggy),
        )
        .unwrap();
        let mut set = with_payee(&bank, "2026-12-04", -30_000, &swiggy);
        set.category_id = Some(other.clone());
        let categorized = transactions::create(&mut conn, &set).unwrap();
        let reconciled = transactions::create(
            &mut conn,
            &with_payee(&bank, "2026-12-05", -40_000, &swiggy),
        )
        .unwrap();
        conn.execute(
            "UPDATE transactions SET cleared = 'reconciled' WHERE id = ?1",
            [&reconciled.id],
        )
        .unwrap();
        let mut moved = transfer(&bank, &savings, 5_000);
        moved.payee_id = Some(swiggy.clone());
        transactions::create_transfer(&mut conn, &moved).unwrap();
        let old =
            transactions::create(&mut conn, &with_payee(&bank, "2025-01-01", -1_000, &swiggy))
                .unwrap();

        let input = rule_input(
            "Food",
            vec![payee_contains("swiggy")],
            vec![RuleAction::SetCategory {
                category_id: food.clone(),
            }],
        );
        let p = preview(
            &conn,
            Some(&rule.id),
            &input,
            Some("2026-01-01"),
            Mode::FillEmpty,
        )
        .unwrap();
        assert_eq!(
            p.matched, 6,
            "three plain, the reconciled one and both transfer sides"
        );
        assert_eq!(p.skipped_reconciled, 1);
        assert_eq!(p.skipped_other, 2, "both sides of the transfer");
        assert_eq!(p.changed, 2, "only the two without a category");
        assert_eq!(p.months, ["2026-11", "2026-12"]);
        assert_eq!(p.shadowed, 0);
        let p_over = preview(
            &conn,
            Some(&rule.id),
            &input,
            Some("2026-01-01"),
            Mode::Overwrite,
        )
        .unwrap();
        assert_eq!(
            p_over.changed, 3,
            "overwrite also changes the categorized one"
        );

        let changed = apply(&mut conn, &rule.id, Some("2026-01-01"), Mode::FillEmpty).unwrap();
        assert_eq!(changed, 2);
        assert_eq!(
            category_of(&conn, &empty_nov.id).as_deref(),
            Some(food.as_str())
        );
        assert_eq!(
            category_of(&conn, &empty_dec.id).as_deref(),
            Some(food.as_str())
        );
        assert_eq!(
            category_of(&conn, &categorized.id).as_deref(),
            Some(other.as_str())
        );
        assert_eq!(category_of(&conn, &reconciled.id), None, "reconciled stays");
        assert_eq!(category_of(&conn, &old.id), None, "before the from date");
        assert!(transactions::violations(&conn).unwrap().is_empty());
        let audits: i64 = conn
            .query_row(
                "SELECT count(*) FROM audit_log WHERE action = 'rule_applied'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(audits, 1);

        assert_eq!(
            apply(&mut conn, &rule.id, Some("2026-01-01"), Mode::FillEmpty).unwrap(),
            0
        );
        assert_eq!(
            apply(&mut conn, &rule.id, None, Mode::Overwrite).unwrap(),
            2,
            "the categorized one and the old one"
        );
        assert_eq!(
            category_of(&conn, &categorized.id).as_deref(),
            Some(food.as_str())
        );
        assert!(transactions::violations(&conn).unwrap().is_empty());
    }

    #[test]
    fn preview_reports_a_rule_hidden_by_an_earlier_one() {
        let mut conn = test_conn();
        let bank = account(&conn, "Bank", "INR", true);
        let (food, other) = (category(&conn, 4), category(&conn, 6));
        let swiggy = payee(&conn, "Swiggy", None);
        create(
            &conn,
            &rule_input(
                "Broad",
                vec![payee_contains("sw")],
                vec![RuleAction::SetCategory { category_id: other }],
            ),
        )
        .unwrap();
        let narrow = rule_input(
            "Narrow",
            vec![payee_contains("swiggy")],
            vec![RuleAction::SetCategory { category_id: food }],
        );
        let saved = create(&conn, &narrow).unwrap();
        transactions::create(
            &mut conn,
            &with_payee(&bank, "2026-12-03", -20_000, &swiggy),
        )
        .unwrap();
        let p = preview(&conn, Some(&saved.id), &narrow, None, Mode::FillEmpty).unwrap();
        assert_eq!((p.matched, p.shadowed), (1, 1));
        // Moved first, nothing is ahead of it.
        let all: Vec<String> = list(&conn)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .rev()
            .collect();
        reorder(&mut conn, &all).unwrap();
        let p = preview(&conn, Some(&saved.id), &narrow, None, Mode::FillEmpty).unwrap();
        assert_eq!(p.shadowed, 0);
        // An unsaved rule counts every saved rule as earlier.
        let p = preview(&conn, None, &narrow, None, Mode::FillEmpty).unwrap();
        assert_eq!(p.shadowed, 1);
    }
}
