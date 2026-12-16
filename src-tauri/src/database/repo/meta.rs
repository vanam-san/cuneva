//! The `meta` row describing this data file, and the first-run seed.

use rusqlite::{Connection, params};

use super::{categories, in_tx, optional};
use crate::database::migrations;
use crate::error::{AppError, AppResult};
use crate::ids::new_id;
use crate::models::MetaInfo;

pub fn info(conn: &Connection) -> AppResult<MetaInfo> {
    let row = optional(conn.query_row(
        "SELECT db_id, created_at, created_on_platform FROM meta WHERE id = 1",
        [],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        },
    ))?
    .ok_or_else(|| AppError::NotFound("data file description (meta)".into()))?;
    Ok(MetaInfo {
        db_id: row.0,
        schema_version: migrations::current_version(conn)?,
        created_at: row.1,
        created_on_platform: row.2,
    })
}

/// On a new data file, write the `meta` row and the default categories, in one transaction.
/// Returns true when it seeded. On an existing file it does nothing, so a user's edits to the
/// default categories are never undone.
pub fn ensure_first_run(conn: &mut Connection, platform: &str) -> AppResult<bool> {
    in_tx(conn, |tx| {
        let seeded: i64 = tx.query_row("SELECT count(*) FROM meta", [], |r| r.get(0))?;
        if seeded > 0 {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO meta (id, db_id, created_on_platform) VALUES (1, ?1, ?2)",
            params![new_id(), platform],
        )?;
        categories::seed_defaults(tx)?;
        Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::test_conn;

    #[test]
    fn first_run_seeds_once() {
        let mut conn = test_conn();
        let meta = info(&conn).unwrap();
        assert_eq!(meta.db_id.len(), 36);
        assert_eq!(meta.schema_version, migrations::latest_version());
        assert_eq!(meta.created_on_platform, "test");
        let groups: i64 = conn
            .query_row("SELECT count(*) FROM category_groups", [], |r| r.get(0))
            .unwrap();
        assert!(groups > 5);

        assert!(!ensure_first_run(&mut conn, "test").unwrap());
        assert_eq!(
            info(&conn).unwrap().db_id,
            meta.db_id,
            "db_id never changes"
        );
        let again: i64 = conn
            .query_row("SELECT count(*) FROM category_groups", [], |r| r.get(0))
            .unwrap();
        assert_eq!(again, groups, "no second seed");
        assert!(
            conn.execute(
                "INSERT INTO meta (id, db_id, created_on_platform) VALUES (2, ?1, 'x')",
                [new_id()],
            )
            .is_err(),
            "meta holds exactly one row"
        );
    }
}
