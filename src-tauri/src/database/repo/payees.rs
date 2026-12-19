//! Payees (merchants and people), each with an optional usual category.

use rusqlite::{Connection, Row, params};

use super::transactions::{GROUP_OF, in_groups};
use super::{NOW, clean_name, expect_changed, in_tx, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, check_opt_id, new_id};
use crate::models::{Payee, PayeeInput, PayeeMergeInput, RuleAction};

fn payee_row(r: &Row<'_>) -> rusqlite::Result<Payee> {
    Ok(Payee {
        id: r.get(0)?,
        name: r.get(1)?,
        default_category_id: r.get(2)?,
    })
}

pub fn list(conn: &Connection) -> AppResult<Vec<Payee>> {
    let mut stmt = conn
        .prepare("SELECT id, name, default_category_id FROM payees ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], payee_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Payee> {
    optional(conn.query_row(
        "SELECT id, name, default_category_id FROM payees WHERE id = ?1",
        [id],
        payee_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("payee {id}")))
}

pub fn create(conn: &Connection, input: &PayeeInput) -> AppResult<Payee> {
    let name = clean_name(&input.name, "payee name", 200)?;
    check_opt_id(input.default_category_id.as_deref(), "category")?;
    let id = new_id();
    conn.execute(
        "INSERT INTO payees (id, name, default_category_id) VALUES (?1, ?2, ?3)",
        params![id, name, input.default_category_id],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, input: &PayeeInput) -> AppResult<Payee> {
    check_id(id, "payee")?;
    let name = clean_name(&input.name, "payee name", 200)?;
    check_opt_id(input.default_category_id.as_deref(), "category")?;
    let changed = conn.execute(
        &format!(
            "UPDATE payees SET name = ?2, default_category_id = ?3, updated_at = {NOW}
              WHERE id = ?1"
        ),
        params![id, name, input.default_category_id],
    )?;
    expect_changed(changed, "payee", id)?;
    get(conn, id)
}

/// The category to suggest for a payee: its default category, or else the category used most
/// often on its last 50 categorized plain transactions and split parts.
pub fn usual_category(conn: &Connection, id: &str) -> AppResult<Option<String>> {
    let payee = get(conn, id)?;
    if payee.default_category_id.is_some() {
        return Ok(payee.default_category_id);
    }
    optional(conn.query_row(
        "SELECT category_id FROM (
             SELECT category_id, date FROM transactions
              WHERE payee_id = ?1 AND category_id IS NOT NULL AND transfer_id IS NULL
              ORDER BY date DESC, id DESC LIMIT 50)
          GROUP BY category_id ORDER BY count(*) DESC, max(date) DESC, category_id LIMIT 1",
        [id],
        |r| r.get(0),
    ))
}

/// Merge payees into one (all or nothing). Transactions, split parts, schedules and
/// "set payee" rule actions of the sources move to the target; the target keeps its default
/// category, or takes the first source's when it has none. Then the sources are deleted.
pub fn merge(conn: &mut Connection, input: &PayeeMergeInput) -> AppResult<Payee> {
    check_id(&input.target_id, "payee")?;
    if input.source_ids.is_empty() || input.source_ids.len() > 500 {
        return Err(AppError::Invalid("choose 1–500 payees to merge".into()));
    }
    for id in &input.source_ids {
        check_id(id, "payee")?;
        if *id == input.target_id {
            return Err(AppError::Invalid(
                "a payee cannot be merged into itself".into(),
            ));
        }
    }
    in_tx(conn, |tx| {
        let target = get(tx, &input.target_id)?;
        let mut default_category = target.default_category_id.clone();
        let mut names = Vec::new();
        for id in &input.source_ids {
            let source = get(tx, id)?;
            if default_category.is_none() {
                default_category = source.default_category_id.clone();
            }
            names.push(source.name);
        }
        for id in &input.source_ids {
            // Rows of a split or transfer may only change while their group is open.
            let groups: Vec<String> = tx
                .prepare(&format!(
                    "SELECT DISTINCT {GROUP_OF} FROM transactions t
                      WHERE t.payee_id = ?1 AND {GROUP_OF} IS NOT NULL"
                ))?
                .query_map([id], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            in_groups(tx, &groups, || {
                tx.execute(
                    &format!(
                        "UPDATE transactions SET payee_id = ?2, updated_at = {NOW}
                          WHERE payee_id = ?1"
                    ),
                    params![id, input.target_id],
                )?;
                Ok(())
            })?;
            tx.execute(
                &format!(
                    "UPDATE schedules SET payee_id = ?2, updated_at = {NOW} WHERE payee_id = ?1"
                ),
                params![id, input.target_id],
            )?;
        }
        retarget_rules(tx, &input.source_ids, &input.target_id)?;
        tx.execute(
            &format!(
                "UPDATE payees SET default_category_id = ?2, updated_at = {NOW} WHERE id = ?1"
            ),
            params![input.target_id, default_category],
        )?;
        let mut delete = tx.prepare_cached("DELETE FROM payees WHERE id = ?1")?;
        for id in &input.source_ids {
            delete.execute([id])?;
        }
        super::meta::audit(
            tx,
            "payee_merge",
            &format!("{} merged into {}", names.join(", "), target.name)
                .chars()
                .take(2000)
                .collect::<String>(),
        )?;
        get(tx, &input.target_id)
    })
}

/// Point "set payee" actions at `target` instead of any of `sources`.
fn retarget_rules(conn: &Connection, sources: &[String], target: &str) -> AppResult<()> {
    let rules: Vec<(String, String)> = conn
        .prepare("SELECT id, actions FROM rules")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, json) in rules {
        let mut actions: Vec<RuleAction> =
            serde_json::from_str(&json).map_err(|e| AppError::Invalid(e.to_string()))?;
        let mut changed = false;
        for action in &mut actions {
            if let RuleAction::SetPayee { payee_id } = action
                && sources.contains(payee_id)
            {
                *payee_id = target.to_string();
                changed = true;
            }
        }
        if changed {
            let json =
                serde_json::to_string(&actions).map_err(|e| AppError::Invalid(e.to_string()))?;
            conn.execute(
                &format!("UPDATE rules SET actions = ?2, updated_at = {NOW} WHERE id = ?1"),
                params![id, json],
            )?;
        }
    }
    Ok(())
}

/// Delete a payee. Transactions keep their amounts and lose only the payee.
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "payee")?;
    let changed = conn.execute("DELETE FROM payees WHERE id = ?1", [id])?;
    expect_changed(changed, "payee", id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{repo::categories, test_conn};

    #[test]
    fn crud_with_default_category() {
        let conn = test_conn();
        let rent = categories::tree(&conn).unwrap()[1].categories[0].id.clone();
        let input = PayeeInput {
            name: "Big Bazaar".into(),
            default_category_id: Some(rent.clone()),
        };
        let payee = create(&conn, &input).unwrap();
        assert_eq!(payee.default_category_id.as_deref(), Some(rent.as_str()));
        assert!(matches!(
            create(
                &conn,
                &PayeeInput {
                    name: "big bazaar".into(),
                    default_category_id: None
                }
            ),
            Err(AppError::Conflict(_))
        ));
        assert!(
            matches!(
                create(
                    &conn,
                    &PayeeInput {
                        name: "Other".into(),
                        default_category_id: Some(new_id())
                    }
                ),
                Err(AppError::Conflict(_))
            ),
            "unknown category"
        );

        // Deleting the category clears the default instead of failing.
        categories::delete(&conn, &rent).unwrap();
        assert_eq!(get(&conn, &payee.id).unwrap().default_category_id, None);

        let renamed = update(
            &conn,
            &payee.id,
            &PayeeInput {
                name: "DMart".into(),
                default_category_id: None,
            },
        )
        .unwrap();
        assert_eq!(renamed.name, "DMart");
        assert_eq!(list(&conn).unwrap().len(), 1);
        delete(&conn, &payee.id).unwrap();
        assert!(matches!(
            delete(&conn, &payee.id),
            Err(AppError::NotFound(_))
        ));
    }

    fn payee(conn: &Connection, name: &str, default_category_id: Option<String>) -> String {
        create(
            conn,
            &PayeeInput {
                name: name.into(),
                default_category_id,
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn usual_category_prefers_the_default_then_the_most_used() {
        use crate::database::repo::transactions::{self, tests::*};
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        let food = category(&conn, 4);
        let rent = category(&conn, 5);
        let shop = payee(&conn, "Shop", None);
        assert_eq!(usual_category(&conn, &shop).unwrap(), None);
        for (cat, n) in [(&food, 3), (&rent, 1)] {
            for _ in 0..n {
                let mut t = plain(&cash, "2026-01-01", -100);
                t.payee_id = Some(shop.clone());
                t.category_id = Some(cat.clone());
                transactions::create(&mut conn, &t).unwrap();
            }
        }
        assert_eq!(usual_category(&conn, &shop).unwrap(), Some(food));
        let landlord = payee(&conn, "Landlord", Some(rent.clone()));
        assert_eq!(usual_category(&conn, &landlord).unwrap(), Some(rent));
    }

    #[test]
    fn merge_moves_everything_to_the_target() {
        use crate::database::repo::transactions::{self, tests::*};
        use crate::database::repo::{rules, schedules};
        use crate::models::{
            Frequency, FrequencyUnit, MatchMode, RuleCondition, RuleInput, ScheduleInput,
            SplitInput, TextOp,
        };
        let mut conn = test_conn();
        let cash = account(&conn, "Cash", "INR", true);
        let bank = account(&conn, "Bank", "INR", true);
        let food = category(&conn, 4);
        let target = payee(&conn, "Amazon", None);
        let b = payee(&conn, "AMAZON.IN", Some(food.clone()));
        let c = payee(&conn, "Amzn Mktp", None);

        let mut t1 = plain(&cash, "2026-01-01", -100);
        t1.payee_id = Some(b.clone());
        let t1 = transactions::create(&mut conn, &t1).unwrap();
        let mut tr = transfer(&bank, &cash, 500);
        tr.payee_id = Some(b.clone());
        let [from, _] = transactions::create_transfer(&mut conn, &tr).unwrap();
        let mut s = plain(&bank, "2026-01-02", -300);
        s.splits = vec![
            SplitInput {
                amount: m(-100),
                category_id: None,
                payee_id: Some(c.clone()),
                notes: String::new(),
            },
            SplitInput {
                amount: m(-200),
                category_id: None,
                payee_id: None,
                notes: String::new(),
            },
        ];
        let split = transactions::create(&mut conn, &s).unwrap();
        let schedule = schedules::create(
            &conn,
            &ScheduleInput {
                name: "Prime".into(),
                account_id: bank.clone(),
                transfer_account_id: None,
                amount: m(-1_500),
                payee_id: Some(b.clone()),
                category_id: None,
                notes: String::new(),
                frequency: Frequency {
                    unit: FrequencyUnit::Month,
                    interval: 1,
                    month_day: Some(1),
                    weekend: None,
                },
                start_date: "2026-01-01".into(),
                end_date: None,
                next_date: None,
                auto_post: false,
                active: true,
            },
        )
        .unwrap();
        let rule = rules::create(
            &conn,
            &RuleInput {
                name: "amzn".into(),
                enabled: true,
                match_mode: MatchMode::All,
                conditions: vec![RuleCondition::Notes {
                    op: TextOp::Contains,
                    value: "amzn".into(),
                }],
                actions: vec![RuleAction::SetPayee {
                    payee_id: c.clone(),
                }],
            },
        )
        .unwrap();

        let merged = merge(
            &mut conn,
            &PayeeMergeInput {
                target_id: target.clone(),
                source_ids: vec![b.clone(), c.clone()],
            },
        )
        .unwrap();
        assert_eq!(
            merged.default_category_id,
            Some(food),
            "taken from a source"
        );
        assert_eq!(
            transactions::get(&conn, &t1.id).unwrap().payee_id,
            Some(target.clone())
        );
        assert_eq!(
            transactions::get(&conn, &from.id).unwrap().payee_id,
            Some(target.clone())
        );
        assert_eq!(
            transactions::get(&conn, &split.id).unwrap().splits[0].payee_id,
            Some(target.clone())
        );
        let moved_schedule = schedules::list(&conn)
            .unwrap()
            .into_iter()
            .find(|s| s.id == schedule.id)
            .unwrap();
        assert_eq!(moved_schedule.payee_id, Some(target.clone()));
        let moved_rule = rules::list(&conn)
            .unwrap()
            .into_iter()
            .find(|r| r.id == rule.id)
            .unwrap();
        assert_eq!(
            moved_rule.actions,
            vec![RuleAction::SetPayee {
                payee_id: target.clone()
            }]
        );
        assert_eq!(list(&conn).unwrap().len(), 1);
        assert!(transactions::violations(&conn).unwrap().is_empty());

        assert!(matches!(
            merge(
                &mut conn,
                &PayeeMergeInput {
                    target_id: target.clone(),
                    source_ids: vec![target],
                }
            ),
            Err(AppError::Invalid(_))
        ));
    }
}
