//! Money in integer minor units and exact decimal exchange rates.
//!
//! * [`Money`] is a signed count of minor units (paise, cents, fils) in some currency. Its
//!   magnitude is capped at 2^53 - 1 so it stays exact as a JSON number in the frontend.
//!   Arithmetic is checked: overflow is an error, never a wrap or a float.
//! * [`Rate`] is a positive decimal kept as its exact text (`"83.20"` is stored as `"83.2"`).
//! * [`convert`] multiplies with integers only and rounds half-even to the target currency.

use std::cmp::Ordering;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

/// Largest magnitude in minor units (2^53 - 1), the largest integer JavaScript represents exactly.
pub const MAX_MINOR: i64 = 9_007_199_254_740_991;

/// Most decimal places any ISO 4217 currency uses (CLF, UYW).
pub const MAX_DECIMALS: u8 = 4;

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "i64", into = "i64")]
pub struct Money(i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub fn new(minor: i64) -> AppResult<Self> {
        if minor.unsigned_abs() > MAX_MINOR as u64 {
            return Err(AppError::Invalid(format!(
                "amount {minor} is outside the supported range"
            )));
        }
        Ok(Self(minor))
    }

    pub fn minor(self) -> i64 {
        self.0
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn checked_add(self, other: Money) -> AppResult<Money> {
        self.0
            .checked_add(other.0)
            .ok_or_else(overflow)
            .and_then(Money::new)
    }

    pub fn checked_sub(self, other: Money) -> AppResult<Money> {
        self.0
            .checked_sub(other.0)
            .ok_or_else(overflow)
            .and_then(Money::new)
    }

    /// Negation never overflows because the range is symmetric.
    pub fn neg(self) -> Money {
        Money(-self.0)
    }

    pub fn abs(self) -> Money {
        Money(self.0.abs())
    }

    /// Sum a list of amounts, failing on overflow.
    pub fn sum<I: IntoIterator<Item = Money>>(items: I) -> AppResult<Money> {
        items
            .into_iter()
            .try_fold(Money::ZERO, |acc, m| acc.checked_add(m))
    }

    /// Parse a plain decimal such as `-1234.5` for a currency with `decimals` places.
    /// More fractional digits than the currency allows is an error, never a silent rounding.
    pub fn parse(text: &str, decimals: u8) -> AppResult<Money> {
        check_decimals(decimals)?;
        let bad = || AppError::Invalid(format!("“{text}” is not a valid amount"));
        let trimmed = text.trim();
        let (negative, digits) = match trimmed.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed)),
        };
        let (int_part, frac_part) = digits.split_once('.').unwrap_or((digits, ""));
        if int_part.is_empty() && frac_part.is_empty() {
            return Err(bad());
        }
        if !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(bad());
        }
        if frac_part.len() > usize::from(decimals) {
            return Err(AppError::Invalid(format!(
                "“{text}” has more than {decimals} decimal place(s)"
            )));
        }
        if int_part.len() > 18 {
            return Err(bad());
        }
        let int_value: i64 = if int_part.is_empty() {
            0
        } else {
            int_part.parse().map_err(|_| bad())?
        };
        let mut frac_value: i64 = if frac_part.is_empty() {
            0
        } else {
            frac_part.parse().map_err(|_| bad())?
        };
        for _ in frac_part.len()..usize::from(decimals) {
            frac_value *= 10;
        }
        let minor = int_value
            .checked_mul(pow10_i64(decimals))
            .and_then(|v| v.checked_add(frac_value))
            .ok_or_else(overflow)?;
        Money::new(if negative { -minor } else { minor })
    }

    /// Plain decimal text with exactly `decimals` places, for example `-1234.50`.
    pub fn format(self, decimals: u8) -> String {
        let scale = pow10_i64(decimals.min(MAX_DECIMALS)) as u64;
        let abs = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        if decimals == 0 {
            return format!("{sign}{abs}");
        }
        format!(
            "{sign}{}.{:0width$}",
            abs / scale,
            abs % scale,
            width = usize::from(decimals)
        )
    }
}

impl TryFrom<i64> for Money {
    type Error = AppError;
    fn try_from(value: i64) -> AppResult<Self> {
        Money::new(value)
    }
}

impl From<Money> for i64 {
    fn from(value: Money) -> i64 {
        value.0
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl rusqlite::ToSql for Money {
    fn to_sql(&self, a: rusqlite::types::Assign<'_>) -> rusqlite::Result<()> {
        self.0.to_sql(a)
    }
}

impl rusqlite::types::FromSql for Money {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let raw = i64::column_result(value)?;
        Money::new(raw).map_err(|e| rusqlite::types::FromSqlError::Other(Box::new(e)))
    }
}

/// Most digits after the point in a rate.
pub const MAX_RATE_DECIMALS: usize = 12;
/// Most significant digits in a rate, which keeps every conversion inside `i128`.
pub const MAX_RATE_DIGITS: usize = 18;

/// A positive exchange rate, exact. Serialized as its canonical decimal text.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rate {
    /// All digits without the point, for example 832 for "83.2".
    mantissa: i128,
    /// Digits after the point, for example 1 for "83.2".
    scale: u32,
    text: String,
}

impl Rate {
    pub fn parse(text: &str) -> AppResult<Rate> {
        let bad = || {
            AppError::Invalid(format!(
                "“{text}” is not a valid exchange rate (use a positive number such as 83.20)"
            ))
        };
        let t = text.trim();
        let (int_part, frac_part) = t.split_once('.').unwrap_or((t, ""));
        if (int_part.is_empty() && frac_part.is_empty())
            || !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(bad());
        }
        let int_part = int_part.trim_start_matches('0');
        let frac_part = frac_part.trim_end_matches('0');
        if frac_part.len() > MAX_RATE_DECIMALS {
            return Err(AppError::Invalid(format!(
                "an exchange rate can have at most {MAX_RATE_DECIMALS} decimal places"
            )));
        }
        let digits = format!("{int_part}{frac_part}");
        let significant = digits.trim_start_matches('0');
        if significant.is_empty() {
            return Err(AppError::Invalid(
                "an exchange rate must be greater than zero".into(),
            ));
        }
        if significant.len() > MAX_RATE_DIGITS {
            return Err(AppError::Invalid(format!(
                "an exchange rate can have at most {MAX_RATE_DIGITS} significant digits"
            )));
        }
        let mantissa: i128 = significant.parse().map_err(|_| bad())?;
        let int_text = if int_part.is_empty() { "0" } else { int_part };
        let text = if frac_part.is_empty() {
            int_text.to_string()
        } else {
            format!("{int_text}.{frac_part}")
        };
        Ok(Rate {
            mantissa,
            scale: frac_part.len() as u32,
            text,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// `self / other`, rounded half-even to as many decimal places as a rate may have
    /// ([`MAX_RATE_DECIMALS`], fewer when the whole part is long, so the result keeps at most
    /// [`MAX_RATE_DIGITS`] significant digits). Used for cross rates (EUR→INR and USD→INR give
    /// EUR→USD), for inverse rates and for quotes per 100 units. Integers only, no floats.
    pub fn divide(&self, other: &Rate) -> AppResult<Rate> {
        // self / other = (m1 / 10^s1) / (m2 / 10^s2) = (m1 · 10^s2) / (m2 · 10^s1)
        let num = self.mantissa * 10_i128.pow(other.scale);
        let den = other.mantissa * 10_i128.pow(self.scale);
        let whole = num / den;
        let whole_digits = if whole == 0 {
            0
        } else {
            whole.to_string().len()
        };
        if whole_digits > MAX_RATE_DIGITS {
            return Err(AppError::Invalid("the exchange rate is too large".into()));
        }
        let places = MAX_RATE_DECIMALS.min(MAX_RATE_DIGITS - whole_digits);
        // Long division, one digit at a time, so nothing overflows i128 (rem < den ≤ 10^30).
        let mut digits = whole;
        let mut rem = num % den;
        for _ in 0..places {
            rem *= 10;
            digits = digits * 10 + rem / den;
            rem %= den;
        }
        match (rem * 2).cmp(&den) {
            Ordering::Greater => digits += 1,
            Ordering::Equal if digits % 2 == 1 => digits += 1,
            _ => {}
        }
        if digits == 0 {
            return Err(AppError::Invalid(
                "the exchange rate is too small to keep".into(),
            ));
        }
        let text = digits.to_string();
        let text = if places == 0 {
            text
        } else {
            let padded = format!("{text:0>width$}", width = places + 1);
            let (int_part, frac_part) = padded.split_at(padded.len() - places);
            format!("{int_part}.{frac_part}")
        };
        Rate::parse(&text)
    }

    /// The rate for one unit when `self` is quoted for `units` units (for example JPY per 100).
    pub fn per_unit(&self, units: u32) -> AppResult<Rate> {
        if units <= 1 {
            return Ok(self.clone());
        }
        self.divide(&Rate::parse(&units.to_string())?)
    }

    /// 1 / `self`: the rate the other way round.
    pub fn inverse(&self) -> AppResult<Rate> {
        Rate::parse("1")?.divide(self)
    }
}

impl TryFrom<String> for Rate {
    type Error = AppError;
    fn try_from(value: String) -> AppResult<Self> {
        Rate::parse(&value)
    }
}

impl From<Rate> for String {
    fn from(value: Rate) -> String {
        value.text
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// Convert `amount` (minor units of a currency with `from_decimals` places) at `rate` into
/// minor units of a currency with `to_decimals` places, rounding half-even.
///
/// Example: USD 50.00 (5000, 2 places) at 83.20 into INR (2 places) = 416000 (₹4,160.00).
pub fn convert(amount: Money, from_decimals: u8, to_decimals: u8, rate: &Rate) -> AppResult<Money> {
    check_decimals(from_decimals)?;
    check_decimals(to_decimals)?;
    // value_to = amount * rate * 10^(to - from)
    let mut num = i128::from(amount.minor())
        .checked_mul(rate.mantissa)
        .ok_or_else(overflow)?;
    let mut den = 10_i128.pow(rate.scale);
    match to_decimals.cmp(&from_decimals) {
        Ordering::Greater => {
            num = num
                .checked_mul(10_i128.pow(u32::from(to_decimals - from_decimals)))
                .ok_or_else(overflow)?;
        }
        Ordering::Less => den *= 10_i128.pow(u32::from(from_decimals - to_decimals)),
        Ordering::Equal => {}
    }
    let rounded = div_round_half_even(num, den);
    let minor = i64::try_from(rounded).map_err(|_| overflow())?;
    Money::new(minor)
}

/// `num / den` rounded to the nearest integer, ties to even. `den` must be positive.
fn div_round_half_even(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    let quotient = num / den;
    let remainder = num % den;
    if remainder == 0 {
        return quotient;
    }
    let away = num.signum();
    match (remainder.abs() * 2).cmp(&den) {
        Ordering::Less => quotient,
        Ordering::Greater => quotient + away,
        Ordering::Equal if quotient % 2 == 0 => quotient,
        Ordering::Equal => quotient + away,
    }
}

fn check_decimals(decimals: u8) -> AppResult<()> {
    if decimals > MAX_DECIMALS {
        return Err(AppError::Invalid(format!(
            "a currency has at most {MAX_DECIMALS} decimal places"
        )));
    }
    Ok(())
}

fn pow10_i64(decimals: u8) -> i64 {
    10_i64.pow(u32::from(decimals))
}

fn overflow() -> AppError {
    AppError::Invalid("amount is outside the supported range".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(s: &str) -> Rate {
        Rate::parse(s).unwrap()
    }

    #[test]
    fn range_is_capped_at_js_safe_integers() {
        assert!(Money::new(MAX_MINOR).is_ok());
        assert!(Money::new(-MAX_MINOR).is_ok());
        assert!(Money::new(MAX_MINOR + 1).is_err());
        assert!(Money::new(i64::MIN).is_err());
        assert!(serde_json::from_str::<Money>("9007199254740992").is_err());
        assert_eq!(
            serde_json::to_string(&Money::new(-5).unwrap()).unwrap(),
            "-5"
        );
    }

    #[test]
    fn arithmetic_is_checked() {
        let max = Money::new(MAX_MINOR).unwrap();
        assert!(max.checked_add(Money::new(1).unwrap()).is_err());
        assert!(max.neg().checked_sub(Money::new(1).unwrap()).is_err());
        assert_eq!(
            Money::new(250)
                .unwrap()
                .checked_sub(Money::new(400).unwrap())
                .unwrap()
                .minor(),
            -150
        );
        let parts = [100, -30, 7].map(|m| Money::new(m).unwrap());
        assert_eq!(Money::sum(parts).unwrap().minor(), 77);
        assert!(Money::sum([max, max]).is_err());
    }

    #[test]
    fn parses_per_currency_decimals() {
        assert_eq!(Money::parse("1234.5", 2).unwrap().minor(), 123_450);
        assert_eq!(Money::parse("-0.07", 2).unwrap().minor(), -7);
        assert_eq!(Money::parse(".5", 2).unwrap().minor(), 50);
        assert_eq!(Money::parse("12.", 2).unwrap().minor(), 1200);
        assert_eq!(Money::parse("1500", 0).unwrap().minor(), 1500); // JPY
        assert_eq!(Money::parse("1.234", 3).unwrap().minor(), 1234); // KWD
        assert_eq!(Money::parse("+3", 3).unwrap().minor(), 3000);
        for bad in ["", "-", ".", "1,000", "1e3", "abc", "1.2.3", "--1", " "] {
            assert!(Money::parse(bad, 2).is_err(), "{bad} should be rejected");
        }
        assert!(Money::parse("1.005", 2).is_err(), "too many decimals");
        assert!(Money::parse("1.5", 0).is_err(), "JPY has no decimals");
        assert!(
            Money::parse("99999999999999999", 2).is_err(),
            "out of range"
        );
        assert!(Money::parse("1", 5).is_err());
    }

    #[test]
    fn formats_per_currency_decimals() {
        assert_eq!(Money::new(123_450).unwrap().format(2), "1234.50");
        assert_eq!(Money::new(-7).unwrap().format(2), "-0.07");
        assert_eq!(Money::new(1500).unwrap().format(0), "1500");
        assert_eq!(Money::new(1234).unwrap().format(3), "1.234");
        assert_eq!(Money::ZERO.format(2), "0.00");
        for (text, d) in [("-1234.56", 2), ("0.001", 3), ("42", 0)] {
            assert_eq!(Money::parse(text, d).unwrap().format(d), text);
        }
    }

    #[test]
    fn rates_are_exact_and_canonical() {
        assert_eq!(rate("83.20").as_str(), "83.2");
        assert_eq!(rate("083.2000").as_str(), "83.2");
        assert_eq!(rate("0.012").as_str(), "0.012");
        assert_eq!(rate(".5").as_str(), "0.5");
        assert_eq!(rate("100").as_str(), "100");
        assert_eq!(rate("100.").as_str(), "100");
        for bad in ["", "0", "0.000", "-1", "1,5", "1e2", "abc", "1.2.3", "."] {
            assert!(Rate::parse(bad).is_err(), "{bad} should be rejected");
        }
        assert!(Rate::parse("1.0000000000001").is_err(), "13 decimals");
        assert!(Rate::parse("1234567890123456789").is_err(), "19 digits");
        let json = serde_json::to_string(&rate("83.20")).unwrap();
        assert_eq!(json, "\"83.2\"");
        assert!(serde_json::from_str::<Rate>("\"-2\"").is_err());
    }

    #[test]
    fn converts_with_currency_decimals() {
        // Gate example: $50 × 83.20 = ₹4,160.00
        let usd50 = Money::parse("50", 2).unwrap();
        assert_eq!(
            convert(usd50, 2, 2, &rate("83.20")).unwrap().minor(),
            416_000
        );
        // JPY (0 places) → INR (2 places): ¥1,000 × 0.5612 = ₹561.20
        let jpy = Money::parse("1000", 0).unwrap();
        assert_eq!(convert(jpy, 0, 2, &rate("0.5612")).unwrap().minor(), 56_120);
        // INR → JPY: ₹100.00 × 1.7819 = ¥178.19 → ¥178
        let inr = Money::parse("100", 2).unwrap();
        assert_eq!(convert(inr, 2, 0, &rate("1.7819")).unwrap().minor(), 178);
        // KWD (3 places) → INR: KD 1.250 × 270.15 = ₹337.6875 → ₹337.69
        let kwd = Money::parse("1.250", 3).unwrap();
        assert_eq!(convert(kwd, 3, 2, &rate("270.15")).unwrap().minor(), 33_769);
        // Negative amounts keep their sign.
        assert_eq!(
            convert(usd50.neg(), 2, 2, &rate("83.2")).unwrap().minor(),
            -416_000
        );
    }

    #[test]
    fn rounds_half_even() {
        // 0.125 → 0.12, 0.135 → 0.14, 0.145 → 0.14, and symmetric for negatives.
        let one = Money::new(100).unwrap();
        assert_eq!(convert(one, 2, 2, &rate("0.125")).unwrap().minor(), 12);
        assert_eq!(convert(one, 2, 2, &rate("0.135")).unwrap().minor(), 14);
        assert_eq!(convert(one, 2, 2, &rate("0.145")).unwrap().minor(), 14);
        assert_eq!(
            convert(one.neg(), 2, 2, &rate("0.125")).unwrap().minor(),
            -12
        );
        assert_eq!(
            convert(one.neg(), 2, 2, &rate("0.135")).unwrap().minor(),
            -14
        );
        assert_eq!(div_round_half_even(5, 2), 2);
        assert_eq!(div_round_half_even(7, 2), 4);
        assert_eq!(div_round_half_even(-5, 2), -2);
        assert_eq!(div_round_half_even(-7, 2), -4);
        assert_eq!(div_round_half_even(7, 3), 2);
        assert_eq!(div_round_half_even(-8, 3), -3);
    }

    #[test]
    fn divides_rates_exactly_half_even() {
        // ECB-style cross: 1 EUR = 90.50 INR and 1 EUR = 1.0850 USD → 1 USD = 83.410138248848 INR.
        assert_eq!(
            rate("90.50").divide(&rate("1.0850")).unwrap().as_str(),
            "83.410138248848"
        );
        assert_eq!(rate("10").divide(&rate("4")).unwrap().as_str(), "2.5");
        assert_eq!(
            rate("1").divide(&rate("3")).unwrap().as_str(),
            "0.333333333333"
        );
        assert_eq!(
            rate("2").divide(&rate("3")).unwrap().as_str(),
            "0.666666666667"
        );
        // A tie at the 12th place rounds to even: 0.0000000000005 → 0, 0.0000000000015 → 0.000000000002.
        assert!(
            rate("0.000000000005").divide(&rate("10")).is_err(),
            "rounds to zero"
        );
        assert_eq!(
            rate("0.000000000015").divide(&rate("10")).unwrap().as_str(),
            "0.000000000002"
        );
        assert_eq!(
            rate("0.000000000025").divide(&rate("10")).unwrap().as_str(),
            "0.000000000002"
        );
        // RBI quotes JPY per 100 yen.
        assert_eq!(rate("56.12").per_unit(100).unwrap().as_str(), "0.5612");
        assert_eq!(rate("83.2").per_unit(1).unwrap().as_str(), "83.2");
        assert_eq!(rate("80").inverse().unwrap().as_str(), "0.0125");
        // A long whole part leaves fewer decimals so 18 significant digits are kept.
        assert_eq!(
            rate("123456789012345").divide(&rate("7")).unwrap().as_str(),
            "17636684144620.7143"
        );
        assert!(
            rate("999999999999999999")
                .divide(&rate("0.000000000001"))
                .is_err()
        );
    }

    #[test]
    fn conversion_overflow_is_an_error() {
        let max = Money::new(MAX_MINOR).unwrap();
        assert!(convert(max, 2, 2, &rate("2")).is_err());
        assert!(convert(max, 0, 4, &rate("999999999999999999")).is_err());
    }
}
