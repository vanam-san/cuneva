//! Conversion into the base currency with the rate in effect on each date (Phase 7).
//!
//! Rates are entered by hand (or loaded from a file) as "1 unit of a currency = rate units of
//! the base currency, from this date on". The rate in effect on a day is the latest one saved
//! on or before it. A rate saved later never changes an earlier day.
//!
//! An amount with no rate on or before its date is not guessed (D23): it is left out of the
//! converted total and counted, so the screen can say "N amounts have no rate".

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::error::AppResult;
use crate::money::{Money, Rate, convert};

/// Every rate into the base currency, by currency and date.
#[derive(Debug, Clone)]
pub struct RateBook {
    base: String,
    decimals: HashMap<String, u8>,
    /// Currency → (date → rate), dates ascending.
    rates: HashMap<String, BTreeMap<String, Rate>>,
}

impl RateBook {
    /// `decimals` lists every currency's minor units; `rates` holds `(from, date, rate)` with
    /// the base currency as the target.
    pub fn new(
        base: &str,
        decimals: HashMap<String, u8>,
        rates: impl IntoIterator<Item = (String, String, Rate)>,
    ) -> RateBook {
        let mut by_currency: HashMap<String, BTreeMap<String, Rate>> = HashMap::new();
        for (from, date, rate) in rates {
            by_currency.entry(from).or_default().insert(date, rate);
        }
        RateBook {
            base: base.to_string(),
            decimals,
            rates: by_currency,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub fn base_decimals(&self) -> u8 {
        self.decimals(&self.base)
    }

    pub fn decimals(&self, currency: &str) -> u8 {
        self.decimals.get(currency).copied().unwrap_or(2)
    }

    /// The rate in effect on `date` and the day it was saved for, if any.
    pub fn rate_on(&self, currency: &str, date: &str) -> Option<(&str, &Rate)> {
        self.rates
            .get(currency)?
            .range(..=date.to_string())
            .next_back()
            .map(|(d, r)| (d.as_str(), r))
    }

    /// `amount` (in `currency`) in the base currency on `date`; `None` when there is no rate.
    pub fn to_base(&self, amount: Money, currency: &str, date: &str) -> AppResult<Option<Money>> {
        if currency == self.base {
            return Ok(Some(amount));
        }
        let Some((_, rate)) = self.rate_on(currency, date) else {
            return Ok(None);
        };
        convert(amount, self.decimals(currency), self.base_decimals(), rate).map(Some)
    }
}

/// A running base-currency total that counts what it could not convert.
#[derive(Debug, Clone, Default)]
pub struct Missing {
    pub count: u32,
    pub currencies: BTreeSet<String>,
}

impl Missing {
    pub fn add(&mut self, currency: &str, rows: u32) {
        self.count = self.count.saturating_add(rows);
        self.currencies.insert(currency.to_string());
    }

    pub fn currency_list(&self) -> Vec<String> {
        self.currencies.iter().cloned().collect()
    }
}

/// Convert, or count the amount as missing a rate and give `None`.
pub fn convert_or_count(
    book: &RateBook,
    missing: &mut Missing,
    amount: Money,
    currency: &str,
    date: &str,
    rows: u32,
) -> AppResult<Option<Money>> {
    let out = book.to_base(amount, currency, date)?;
    if out.is_none() && !amount.is_zero() {
        missing.add(currency, rows);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> RateBook {
        let decimals = HashMap::from([
            ("INR".to_string(), 2),
            ("USD".to_string(), 2),
            ("JPY".to_string(), 0),
            ("KWD".to_string(), 3),
        ]);
        RateBook::new(
            "INR",
            decimals,
            [
                ("USD", "2026-01-01", "83.20"),
                ("USD", "2026-03-01", "84.00"),
                ("JPY", "2026-01-01", "0.5612"),
                ("KWD", "2026-01-01", "270.15"),
            ]
            .map(|(c, d, r)| (c.to_string(), d.to_string(), Rate::parse(r).unwrap())),
        )
    }

    fn m(v: i64) -> Money {
        Money::new(v).unwrap()
    }

    #[test]
    fn gate_rounding_cases() {
        let b = book();
        // $50 × 83.20 = ₹4,160.00
        assert_eq!(
            b.to_base(m(5_000), "USD", "2026-02-15").unwrap(),
            Some(m(416_000))
        );
        // ¥1,000 (no decimals) × 0.5612 = ₹561.20
        assert_eq!(
            b.to_base(m(1_000), "JPY", "2026-02-15").unwrap(),
            Some(m(56_120))
        );
        // KD 1.250 (3 decimals) × 270.15 = ₹337.6875 → ₹337.69
        assert_eq!(
            b.to_base(m(1_250), "KWD", "2026-02-15").unwrap(),
            Some(m(33_769))
        );
        assert_eq!(
            b.to_base(m(-123), "INR", "1999-01-01").unwrap(),
            Some(m(-123))
        );
    }

    #[test]
    fn a_rate_change_affects_only_later_dates() {
        let b = book();
        assert_eq!(b.rate_on("USD", "2026-02-28").unwrap().1.as_str(), "83.2");
        assert_eq!(b.rate_on("USD", "2026-03-01").unwrap().1.as_str(), "84");
        assert_eq!(
            b.to_base(m(100), "USD", "2026-02-28").unwrap(),
            Some(m(8_320))
        );
        assert_eq!(
            b.to_base(m(100), "USD", "2026-03-01").unwrap(),
            Some(m(8_400))
        );
        assert_eq!(
            b.to_base(m(100), "USD", "2027-01-01").unwrap(),
            Some(m(8_400))
        );
    }

    #[test]
    fn no_rate_before_the_date_is_counted_not_guessed() {
        let b = book();
        let mut missing = Missing::default();
        let out = convert_or_count(&b, &mut missing, m(100), "USD", "2025-12-31", 2).unwrap();
        assert_eq!(out, None);
        assert_eq!(missing.count, 2);
        assert!(
            convert_or_count(&b, &mut missing, m(5), "EUR", "2026-05-01", 1)
                .unwrap()
                .is_none()
        );
        assert_eq!(missing.currency_list(), vec!["EUR", "USD"]);
    }
}
