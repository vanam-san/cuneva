//! Payees (merchants and people), each with an optional usual category.

use rusqlite::{Connection, Row, params};

use super::{NOW, clean_name, expect_changed, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, check_opt_id, new_id};
use crate::models::{Payee, PayeeInput};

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
}
