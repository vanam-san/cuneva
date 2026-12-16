//! Free-form tags (Sure style) attached to transactions.

use rusqlite::{Connection, Row, params};

use super::{NOW, clean_name, expect_changed, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, new_id};
use crate::models::{Tag, TagInput};

fn tag_row(r: &Row<'_>) -> rusqlite::Result<Tag> {
    Ok(Tag {
        id: r.get(0)?,
        name: r.get(1)?,
        color: r.get(2)?,
    })
}

fn check_color(color: Option<&str>) -> AppResult<Option<String>> {
    match color {
        None => Ok(None),
        Some(c) => {
            let lower = c.to_ascii_lowercase();
            let ok = lower.len() == 7
                && lower.starts_with('#')
                && lower[1..].bytes().all(|b| b.is_ascii_hexdigit());
            if ok {
                Ok(Some(lower))
            } else {
                Err(AppError::Invalid(format!(
                    "tag colour “{c}” must look like #1a2b3c"
                )))
            }
        }
    }
}

pub fn list(conn: &Connection) -> AppResult<Vec<Tag>> {
    let mut stmt = conn.prepare("SELECT id, name, color FROM tags ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], tag_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Tag> {
    optional(conn.query_row(
        "SELECT id, name, color FROM tags WHERE id = ?1",
        [id],
        tag_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("tag {id}")))
}

pub fn create(conn: &Connection, input: &TagInput) -> AppResult<Tag> {
    let name = clean_name(&input.name, "tag name", 60)?;
    let color = check_color(input.color.as_deref())?;
    let id = new_id();
    conn.execute(
        "INSERT INTO tags (id, name, color) VALUES (?1, ?2, ?3)",
        params![id, name, color],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, input: &TagInput) -> AppResult<Tag> {
    check_id(id, "tag")?;
    let name = clean_name(&input.name, "tag name", 60)?;
    let color = check_color(input.color.as_deref())?;
    let changed = conn.execute(
        &format!("UPDATE tags SET name = ?2, color = ?3, updated_at = {NOW} WHERE id = ?1"),
        params![id, name, color],
    )?;
    expect_changed(changed, "tag", id)?;
    get(conn, id)
}

/// Delete a tag and remove it from every transaction.
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "tag")?;
    let changed = conn.execute("DELETE FROM tags WHERE id = ?1", [id])?;
    expect_changed(changed, "tag", id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::test_conn;

    #[test]
    fn crud_and_colour_check() {
        let conn = test_conn();
        let tag = create(
            &conn,
            &TagInput {
                name: "Trip to Goa".into(),
                color: Some("#FFAA00".into()),
            },
        )
        .unwrap();
        assert_eq!(tag.color.as_deref(), Some("#ffaa00"));
        for bad in ["red", "#ffaa0", "#ggaa00", "ffaa000"] {
            assert!(matches!(
                create(
                    &conn,
                    &TagInput {
                        name: "x".into(),
                        color: Some(bad.into())
                    }
                ),
                Err(AppError::Invalid(_))
            ));
        }
        let updated = update(
            &conn,
            &tag.id,
            &TagInput {
                name: "Goa 2026".into(),
                color: None,
            },
        )
        .unwrap();
        assert_eq!(updated.color, None);
        assert_eq!(list(&conn).unwrap().len(), 1);
        delete(&conn, &tag.id).unwrap();
        assert!(list(&conn).unwrap().is_empty());
    }
}
