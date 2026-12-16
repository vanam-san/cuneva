//! Category groups and categories (Actual style), plus the default set seeded at first run.

use rusqlite::{Connection, Row, params};

use super::{NOW, clean_name, count, decode, expect_changed, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_id, new_id};
use crate::models::{Category, CategoryGroup, CategoryGroupInput, CategoryInput, CategoryKind};

/// Default categories for an Indian household. Users rename, hide or delete them freely.
const DEFAULTS: &[(&str, CategoryKind, &[&str])] = &[
    (
        "Income",
        CategoryKind::Income,
        &[
            "Salary",
            "Business income",
            "Interest and dividends",
            "Other income",
        ],
    ),
    (
        "Housing",
        CategoryKind::Expense,
        &[
            "Rent",
            "Home maintenance",
            "Electricity",
            "Water",
            "Cooking gas",
        ],
    ),
    (
        "Food",
        CategoryKind::Expense,
        &["Groceries", "Dining out", "Food delivery"],
    ),
    (
        "Transport",
        CategoryKind::Expense,
        &[
            "Fuel",
            "Public transport",
            "Cabs and autos",
            "Vehicle maintenance",
        ],
    ),
    (
        "Bills",
        CategoryKind::Expense,
        &[
            "Mobile and internet",
            "Subscriptions",
            "Insurance",
            "Bank charges",
        ],
    ),
    (
        "Health",
        CategoryKind::Expense,
        &["Doctor and hospital", "Medicines", "Fitness"],
    ),
    (
        "Shopping",
        CategoryKind::Expense,
        &["Clothing", "Electronics", "Household items"],
    ),
    (
        "Lifestyle",
        CategoryKind::Expense,
        &["Entertainment", "Travel", "Hobbies"],
    ),
    (
        "Education",
        CategoryKind::Expense,
        &["School and college fees", "Books and courses"],
    ),
    (
        "Personal",
        CategoryKind::Expense,
        &["Personal care", "Gifts and donations"],
    ),
    (
        "Taxes",
        CategoryKind::Expense,
        &["Income tax", "Other taxes"],
    ),
];

pub(crate) fn seed_defaults(conn: &Connection) -> AppResult<()> {
    for (group_order, (group, kind, names)) in DEFAULTS.iter().enumerate() {
        let group_id = new_id();
        conn.execute(
            "INSERT INTO category_groups (id, name, kind, sort_order) VALUES (?1, ?2, ?3, ?4)",
            params![group_id, group, kind.as_str(), group_order as i64],
        )?;
        for (order, name) in names.iter().enumerate() {
            conn.execute(
                "INSERT INTO categories (id, group_id, name, sort_order) VALUES (?1, ?2, ?3, ?4)",
                params![new_id(), group_id, name, order as i64],
            )?;
        }
    }
    Ok(())
}

fn category_row(r: &Row<'_>) -> rusqlite::Result<Category> {
    Ok(Category {
        id: r.get(0)?,
        group_id: r.get(1)?,
        name: r.get(2)?,
        hidden: r.get(3)?,
        sort_order: r.get(4)?,
    })
}

fn group_row(r: &Row<'_>) -> rusqlite::Result<CategoryGroup> {
    let kind: String = r.get(2)?;
    Ok(CategoryGroup {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: decode(CategoryKind::parse(&kind), 2, &kind)?,
        hidden: r.get(3)?,
        sort_order: r.get(4)?,
        categories: Vec::new(),
    })
}

/// Every group with its categories, in display order.
pub fn tree(conn: &Connection) -> AppResult<Vec<CategoryGroup>> {
    let mut groups: Vec<CategoryGroup> = conn
        .prepare(
            "SELECT id, name, kind, hidden, sort_order FROM category_groups
              ORDER BY kind DESC, sort_order, name",
        )?
        .query_map([], group_row)?
        .collect::<Result<_, _>>()?;
    let mut stmt = conn.prepare(
        "SELECT id, group_id, name, hidden, sort_order FROM categories ORDER BY sort_order, name",
    )?;
    for category in stmt.query_map([], category_row)? {
        let category = category?;
        if let Some(group) = groups.iter_mut().find(|g| g.id == category.group_id) {
            group.categories.push(category);
        }
    }
    Ok(groups)
}

pub fn get_group(conn: &Connection, id: &str) -> AppResult<CategoryGroup> {
    let mut group = optional(conn.query_row(
        "SELECT id, name, kind, hidden, sort_order FROM category_groups WHERE id = ?1",
        [id],
        group_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("category group {id}")))?;
    group.categories = conn
        .prepare(
            "SELECT id, group_id, name, hidden, sort_order FROM categories
              WHERE group_id = ?1 ORDER BY sort_order, name",
        )?
        .query_map([id], category_row)?
        .collect::<Result<_, _>>()?;
    Ok(group)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Category> {
    optional(conn.query_row(
        "SELECT id, group_id, name, hidden, sort_order FROM categories WHERE id = ?1",
        [id],
        category_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("category {id}")))
}

pub fn create_group(conn: &Connection, input: &CategoryGroupInput) -> AppResult<CategoryGroup> {
    let name = clean_name(&input.name, "group name", 100)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO category_groups (id, name, kind, hidden, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            name,
            input.kind.as_str(),
            input.hidden,
            input.sort_order
        ],
    )?;
    get_group(conn, &id)
}

pub fn update_group(
    conn: &Connection,
    id: &str,
    input: &CategoryGroupInput,
) -> AppResult<CategoryGroup> {
    check_id(id, "category group")?;
    let name = clean_name(&input.name, "group name", 100)?;
    let changed = conn.execute(
        &format!(
            "UPDATE category_groups SET name = ?2, kind = ?3, hidden = ?4, sort_order = ?5,
                    updated_at = {NOW}
              WHERE id = ?1"
        ),
        params![
            id,
            name,
            input.kind.as_str(),
            input.hidden,
            input.sort_order
        ],
    )?;
    expect_changed(changed, "category group", id)?;
    get_group(conn, id)
}

/// Delete an empty group. A group that still holds categories is refused.
pub fn delete_group(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "category group")?;
    let n = count(
        conn,
        "SELECT count(*) FROM categories WHERE group_id = ?1",
        id,
    )?;
    if n > 0 {
        return Err(AppError::Conflict(format!(
            "the group still has {n} categor{}; move or delete them first",
            if n == 1 { "y" } else { "ies" }
        )));
    }
    let changed = conn.execute("DELETE FROM category_groups WHERE id = ?1", [id])?;
    expect_changed(changed, "category group", id)
}

pub fn create(conn: &Connection, input: &CategoryInput) -> AppResult<Category> {
    check_id(&input.group_id, "category group")?;
    let name = clean_name(&input.name, "category name", 100)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO categories (id, group_id, name, hidden, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, input.group_id, name, input.hidden, input.sort_order],
    )?;
    get(conn, &id)
}

pub fn update(conn: &Connection, id: &str, input: &CategoryInput) -> AppResult<Category> {
    check_id(id, "category")?;
    check_id(&input.group_id, "category group")?;
    let name = clean_name(&input.name, "category name", 100)?;
    let changed = conn.execute(
        &format!(
            "UPDATE categories SET group_id = ?2, name = ?3, hidden = ?4, sort_order = ?5,
                    updated_at = {NOW}
              WHERE id = ?1"
        ),
        params![id, input.group_id, name, input.hidden, input.sort_order],
    )?;
    expect_changed(changed, "category", id)?;
    get(conn, id)
}

/// Delete a category no transaction uses. Its budget amounts go with it; payees and schedules
/// that defaulted to it lose the default.
pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "category")?;
    let n = count(
        conn,
        "SELECT count(*) FROM transactions WHERE category_id = ?1",
        id,
    )?;
    if n > 0 {
        return Err(AppError::Conflict(format!(
            "{n} transaction(s) use this category; recategorize them or hide the category instead"
        )));
    }
    let changed = conn.execute("DELETE FROM categories WHERE id = ?1", [id])?;
    expect_changed(changed, "category", id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::test_conn;

    fn group_input(name: &str) -> CategoryGroupInput {
        CategoryGroupInput {
            name: name.into(),
            kind: CategoryKind::Expense,
            hidden: false,
            sort_order: 99,
        }
    }

    #[test]
    fn defaults_are_seeded_in_order() {
        let conn = test_conn();
        let tree = tree(&conn).unwrap();
        assert_eq!(tree.len(), DEFAULTS.len());
        assert_eq!(tree[0].name, "Income", "income groups come first");
        assert_eq!(tree[0].kind, CategoryKind::Income);
        assert_eq!(tree[0].categories[0].name, "Salary");
        let total: usize = tree.iter().map(|g| g.categories.len()).sum();
        let expected: usize = DEFAULTS.iter().map(|d| d.2.len()).sum();
        assert_eq!(total, expected);
    }

    #[test]
    fn crud_and_constraints() {
        let conn = test_conn();
        let group = create_group(&conn, &group_input("  Pets  ")).unwrap();
        assert_eq!(group.name, "Pets", "names are trimmed");
        assert!(
            matches!(
                create_group(&conn, &group_input("pets")),
                Err(AppError::Conflict(_))
            ),
            "names are unique ignoring case"
        );
        assert!(matches!(
            create_group(&conn, &group_input("   ")),
            Err(AppError::Invalid(_))
        ));

        let input = CategoryInput {
            group_id: group.id.clone(),
            name: "Vet".into(),
            hidden: false,
            sort_order: 0,
        };
        let vet = create(&conn, &input).unwrap();
        assert!(matches!(create(&conn, &input), Err(AppError::Conflict(_))));
        let hidden = update(
            &conn,
            &vet.id,
            &CategoryInput {
                hidden: true,
                name: "Vet bills".into(),
                ..input.clone()
            },
        )
        .unwrap();
        assert!(hidden.hidden);
        assert_eq!(hidden.name, "Vet bills");

        assert!(matches!(
            delete_group(&conn, &group.id),
            Err(AppError::Conflict(_))
        ));
        delete(&conn, &vet.id).unwrap();
        delete_group(&conn, &group.id).unwrap();
        assert!(matches!(
            get_group(&conn, &group.id),
            Err(AppError::NotFound(_))
        ));

        let orphan = CategoryInput {
            group_id: new_id(),
            ..input
        };
        assert!(matches!(create(&conn, &orphan), Err(AppError::Conflict(_))));
    }
}
