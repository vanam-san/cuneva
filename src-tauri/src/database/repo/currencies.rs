//! ISO 4217 currencies and manually entered exchange rates.

use rusqlite::{Connection, Row, params};

use super::{NOW, expect_changed, in_tx, optional};
use crate::error::{AppError, AppResult};
use crate::ids::{check_date, check_id, new_id};
use crate::models::{Currency, ExchangeRate, ExchangeRateInput};
use crate::money::Rate;

const CURRENCY_COLUMNS: &str = "code, name, symbol, decimals, enabled, is_base";

fn currency_row(r: &Row<'_>) -> rusqlite::Result<Currency> {
    Ok(Currency {
        code: r.get(0)?,
        name: r.get(1)?,
        symbol: r.get(2)?,
        decimals: r.get(3)?,
        enabled: r.get(4)?,
        is_base: r.get(5)?,
    })
}

/// All currencies: the base first, then enabled ones, then the rest, each by code.
pub fn list(conn: &Connection) -> AppResult<Vec<Currency>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {CURRENCY_COLUMNS} FROM currencies ORDER BY is_base DESC, enabled DESC, code"
    ))?;
    let rows = stmt.query_map([], currency_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(conn: &Connection, code: &str) -> AppResult<Currency> {
    optional(conn.query_row(
        &format!("SELECT {CURRENCY_COLUMNS} FROM currencies WHERE code = ?1"),
        [code],
        currency_row,
    ))?
    .ok_or_else(|| AppError::NotFound(format!("currency {code}")))
}

pub fn base(conn: &Connection) -> AppResult<Currency> {
    optional(conn.query_row(
        &format!("SELECT {CURRENCY_COLUMNS} FROM currencies WHERE is_base = 1"),
        [],
        currency_row,
    ))?
    .ok_or_else(|| AppError::NotFound("base currency".into()))
}

/// Switch a currency on or off. The base currency cannot be switched off.
pub fn set_enabled(conn: &Connection, code: &str, enabled: bool) -> AppResult<Currency> {
    let changed = conn.execute(
        "UPDATE currencies SET enabled = ?2 WHERE code = ?1",
        params![code, enabled],
    )?;
    expect_changed(changed, "currency", code)?;
    get(conn, code)
}

/// Make `code` the base currency (it is switched on as well).
pub fn set_base(conn: &mut Connection, code: &str) -> AppResult<Currency> {
    in_tx(conn, |tx| {
        get(tx, code)?;
        tx.execute("UPDATE currencies SET is_base = 0 WHERE is_base = 1", [])?;
        tx.execute(
            "UPDATE currencies SET is_base = 1, enabled = 1 WHERE code = ?1",
            [code],
        )?;
        get(tx, code)
    })
}

// ------------------------------------------------------------------------------ rates

const RATE_COLUMNS: &str = "id, from_currency, to_currency, date, rate";

fn rate_row(r: &Row<'_>) -> rusqlite::Result<ExchangeRate> {
    let text: String = r.get(4)?;
    let rate = Rate::parse(&text).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(ExchangeRate {
        id: r.get(0)?,
        from_currency: r.get(1)?,
        to_currency: r.get(2)?,
        date: r.get(3)?,
        rate,
    })
}

/// Saved rates, newest first; optionally only those from one currency.
pub fn list_rates(conn: &Connection, from_currency: Option<&str>) -> AppResult<Vec<ExchangeRate>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {RATE_COLUMNS} FROM exchange_rates
          WHERE ?1 IS NULL OR from_currency = ?1
          ORDER BY from_currency, to_currency, date DESC"
    ))?;
    let rows = stmt.query_map([from_currency], rate_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Save the rate for a currency pair on a date, replacing any rate already saved for that day.
pub fn set_rate(conn: &mut Connection, input: &ExchangeRateInput) -> AppResult<ExchangeRate> {
    check_date(&input.date, "rate date")?;
    in_tx(conn, |tx| {
        let from = get(tx, &input.from_currency)?;
        let to = match &input.to_currency {
            Some(code) => get(tx, code)?,
            None => base(tx)?,
        };
        if from.code == to.code {
            return Err(AppError::Invalid(
                "a rate needs two different currencies".into(),
            ));
        }
        tx.execute(
            &format!(
                "INSERT INTO exchange_rates (id, from_currency, to_currency, date, rate)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (from_currency, to_currency, date)
                 DO UPDATE SET rate = excluded.rate, updated_at = {NOW}"
            ),
            params![
                new_id(),
                from.code,
                to.code,
                input.date,
                input.rate.as_str()
            ],
        )?;
        Ok(tx.query_row(
            &format!(
                "SELECT {RATE_COLUMNS} FROM exchange_rates
                  WHERE from_currency = ?1 AND to_currency = ?2 AND date = ?3"
            ),
            params![from.code, to.code, input.date],
            rate_row,
        )?)
    })
}

pub fn delete_rate(conn: &Connection, id: &str) -> AppResult<()> {
    check_id(id, "rate")?;
    let changed = conn.execute("DELETE FROM exchange_rates WHERE id = ?1", [id])?;
    expect_changed(changed, "rate", id)
}

/// The rate in effect on `date`: the latest one saved on or before that day.
pub fn find_rate(
    conn: &Connection,
    from_currency: &str,
    to_currency: &str,
    date: &str,
) -> AppResult<Option<ExchangeRate>> {
    check_date(date, "date")?;
    optional(conn.query_row(
        &format!(
            "SELECT {RATE_COLUMNS} FROM exchange_rates
              WHERE from_currency = ?1 AND to_currency = ?2 AND date <= ?3
              ORDER BY date DESC LIMIT 1"
        ),
        params![from_currency, to_currency, date],
        rate_row,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::test_conn;

    fn rate_input(from: &str, date: &str, rate: &str) -> ExchangeRateInput {
        ExchangeRateInput {
            from_currency: from.into(),
            to_currency: None,
            date: date.into(),
            rate: Rate::parse(rate).unwrap(),
        }
    }

    #[test]
    fn seed_has_inr_as_enabled_base_and_iso_decimals() {
        let conn = test_conn();
        let base = base(&conn).unwrap();
        assert_eq!(base.code, "INR");
        assert!(base.enabled && base.is_base);
        assert_eq!(base.symbol, "₹");
        assert_eq!(get(&conn, "JPY").unwrap().decimals, 0);
        assert_eq!(get(&conn, "KWD").unwrap().decimals, 3);
        assert_eq!(get(&conn, "USD").unwrap().decimals, 2);
        let all = list(&conn).unwrap();
        assert!(all.len() > 150, "ISO 4217 list seeded, got {}", all.len());
        assert_eq!(all[0].code, "INR");
        assert_eq!(all.iter().filter(|c| c.enabled).count(), 1);
    }

    #[test]
    fn base_cannot_be_disabled_and_can_move() {
        let mut conn = test_conn();
        assert!(matches!(
            set_enabled(&conn, "INR", false),
            Err(AppError::Conflict(_))
        ));
        assert!(set_enabled(&conn, "USD", true).unwrap().enabled);
        assert!(matches!(
            set_enabled(&conn, "XXX", true),
            Err(AppError::NotFound(_))
        ));
        let usd = set_base(&mut conn, "USD").unwrap();
        assert!(usd.is_base);
        assert_eq!(base(&conn).unwrap().code, "USD");
        assert!(!get(&conn, "INR").unwrap().is_base);
        // Exactly one base, enforced by a unique index.
        assert!(
            conn.execute(
                "UPDATE currencies SET is_base = 1, enabled = 1 WHERE code = 'EUR'",
                []
            )
            .is_err()
        );
    }

    #[test]
    fn rates_replace_same_day_and_apply_from_their_date() {
        let mut conn = test_conn();
        set_rate(&mut conn, &rate_input("USD", "2026-01-01", "83.20")).unwrap();
        let replaced = set_rate(&mut conn, &rate_input("USD", "2026-01-01", "83.25")).unwrap();
        assert_eq!(replaced.rate.as_str(), "83.25");
        assert_eq!(replaced.to_currency, "INR");
        set_rate(&mut conn, &rate_input("USD", "2026-02-01", "84")).unwrap();
        assert_eq!(list_rates(&conn, Some("USD")).unwrap().len(), 2);

        assert!(
            find_rate(&conn, "USD", "INR", "2025-12-31")
                .unwrap()
                .is_none()
        );
        let jan = find_rate(&conn, "USD", "INR", "2026-01-31")
            .unwrap()
            .unwrap();
        assert_eq!(jan.rate.as_str(), "83.25");
        let feb = find_rate(&conn, "USD", "INR", "2026-06-30")
            .unwrap()
            .unwrap();
        assert_eq!(feb.rate.as_str(), "84");

        delete_rate(&conn, &feb.id).unwrap();
        assert_eq!(list_rates(&conn, None).unwrap().len(), 1);
        assert!(matches!(
            delete_rate(&conn, &feb.id),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn rate_rejects_same_currency_and_bad_text_in_db() {
        let mut conn = test_conn();
        assert!(set_rate(&mut conn, &rate_input("INR", "2026-01-01", "1")).is_err());
        assert!(set_rate(&mut conn, &rate_input("ZZZ", "2026-01-01", "1")).is_err());
        assert!(set_rate(&mut conn, &rate_input("USD", "2026-02-30", "1")).is_err());
        let err = conn.execute(
            "INSERT INTO exchange_rates (id, from_currency, to_currency, date, rate)
             VALUES ('00000000-0000-7000-8000-000000000000', 'USD', 'INR', '2026-01-01', '-1')",
            [],
        );
        assert!(err.is_err(), "the schema refuses a negative rate");
    }
}
