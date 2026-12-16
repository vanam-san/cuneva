//! Ordered auto-categorization rules. Conditions and actions are typed and stored as JSON.
//! Matching and applying rules arrives in Phase 6.

use rusqlite::{Connection, Row, params};

use super::{NOW, clean_name, count, expect_changed, in_tx, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, new_id};
use crate::models::{MatchMode, Rule, RuleAction, RuleCondition, RuleInput};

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
            RuleCondition::Amount { .. } => {}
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
                value: m(-500)
            }
        );
        // The schema refuses non-array JSON.
        assert!(conn.execute(
            "INSERT INTO rules (id, name, position, conditions, actions) VALUES (?1, 'x', 0, '{}', '[]')",
            [new_id()],
        ).is_err());
    }
}
