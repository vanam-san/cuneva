//! Calendar dates as `YYYY-MM-DD` text: pure calendar maths with no time of day and no time
//! zone. "Today" is the phone's local date, sent by the frontend and checked against the
//! clock with [`check_today`].

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{AppError, AppResult};

/// Dates outside these years are refused, as in [`crate::ids::check_date`].
pub const MIN_YEAR: i64 = 1900;
pub const MAX_YEAR: i64 = 2999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i64,
    month: u32,
    day: u32,
}

pub fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 (H. Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

impl Date {
    /// A date in the supported range, or `None`.
    pub fn new(year: i64, month: u32, day: u32) -> Option<Date> {
        ((MIN_YEAR..=MAX_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month))
        .then_some(Date { year, month, day })
    }

    /// The given day of a month, or its last day when the month is shorter
    /// (31 → 30 in April, 29/30/31 → 28 or 29 in February).
    pub fn clamped(year: i64, month: u32, day: u32) -> Option<Date> {
        if !(MIN_YEAR..=MAX_YEAR).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        Date::new(year, month, day.clamp(1, days_in_month(year, month)))
    }

    pub fn parse(text: &str) -> Option<Date> {
        let b = text.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let digits = |s: &str| {
            s.bytes()
                .all(|c| c.is_ascii_digit())
                .then(|| s.parse::<i64>().ok())
                .flatten()
        };
        let year = digits(&text[0..4])?;
        let month = u32::try_from(digits(&text[5..7])?).ok()?;
        let day = u32::try_from(digits(&text[8..10])?).ok()?;
        Date::new(year, month, day)
    }

    /// Parse a date the frontend sent, with a readable error.
    pub fn parse_input(text: &str, what: &str) -> AppResult<Date> {
        Date::parse(text).ok_or_else(|| {
            AppError::Invalid(format!("{what} “{text}” is not a valid date (YYYY-MM-DD)"))
        })
    }

    pub fn year(self) -> i64 {
        self.year
    }

    pub fn month(self) -> u32 {
        self.month
    }

    pub fn day(self) -> u32 {
        self.day
    }

    /// Days since 1970-01-01.
    pub fn to_days(self) -> i64 {
        days_from_civil(self.year, i64::from(self.month), i64::from(self.day))
    }

    pub fn from_days(days: i64) -> Option<Date> {
        let (y, m, d) = civil_from_days(days);
        Date::new(y, m, d)
    }

    pub fn add_days(self, days: i64) -> Option<Date> {
        Date::from_days(self.to_days().checked_add(days)?)
    }

    /// Whole days from `self` to `other` (negative when `other` is earlier).
    pub fn days_until(self, other: Date) -> i64 {
        other.to_days() - self.to_days()
    }

    /// 0 = Monday … 6 = Sunday. 1970-01-01 was a Thursday.
    pub fn weekday(self) -> u32 {
        (self.to_days() + 3).rem_euclid(7) as u32
    }

    pub fn is_weekend(self) -> bool {
        self.weekday() >= 5
    }

    /// Months since January of year 0, for month arithmetic.
    pub fn month_index(self) -> i64 {
        self.year * 12 + i64::from(self.month) - 1
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Today's date in UTC, from the system clock.
pub fn utc_today() -> Date {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Date::from_days(secs.div_euclid(86_400)).unwrap_or(Date {
        year: 1970,
        month: 1,
        day: 1,
    })
}

/// Accept the phone's local date. Every time zone is between UTC−12 and UTC+14, so the local
/// date is at most one day either side of the UTC date; anything else is a wrong value.
pub fn check_today(text: &str) -> AppResult<Date> {
    check_today_against(text, utc_today())
}

pub fn check_today_against(text: &str, utc: Date) -> AppResult<Date> {
    let today = Date::parse_input(text, "today")?;
    if utc.days_until(today).abs() > 1 {
        return Err(AppError::Invalid(format!(
            "today “{today}” does not match the phone's clock"
        )));
    }
    Ok(today)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    #[test]
    fn leap_years() {
        assert!(is_leap(2000), "divisible by 400");
        assert!(!is_leap(2100), "divisible by 100, not 400");
        assert!(!is_leap(1900));
        assert!(is_leap(2024) && is_leap(2028));
        assert!(!is_leap(2026));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2026, 4), 30);
    }

    #[test]
    fn parse_and_format() {
        assert_eq!(d("2026-02-28").to_string(), "2026-02-28");
        for bad in [
            "2026-02-29",
            "2100-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-1-01",
            "1899-12-31",
            "3000-01-01",
            "２０２６-01-01",
            "2026/01/01",
        ] {
            assert!(Date::parse(bad).is_none(), "{bad}");
        }
        assert!(Date::parse("2000-02-29").is_some());
    }

    #[test]
    fn day_numbers_round_trip() {
        assert_eq!(d("1970-01-01").to_days(), 0);
        assert_eq!(d("2000-03-01").to_days(), 11_017);
        let mut day = d("1900-01-01");
        let end = d("2101-01-01");
        let mut n = day.to_days();
        while day < end {
            assert_eq!(Date::from_days(n), Some(day));
            day = day.add_days(1).unwrap();
            n += 1;
            assert_eq!(day.to_days(), n);
        }
        assert_eq!(d("2024-02-28").add_days(1), Some(d("2024-02-29")));
        assert_eq!(d("2026-02-28").add_days(1), Some(d("2026-03-01")));
        assert_eq!(d("2026-12-31").add_days(1), Some(d("2027-01-01")));
        assert_eq!(d("2026-01-01").add_days(-1), Some(d("2025-12-31")));
        assert_eq!(d("2999-12-31").add_days(1), None, "out of range");
        assert_eq!(d("2026-01-01").days_until(d("2027-01-01")), 365);
        assert_eq!(d("2028-01-01").days_until(d("2029-01-01")), 366);
    }

    #[test]
    fn weekdays() {
        assert_eq!(d("1970-01-01").weekday(), 3, "Thursday");
        assert_eq!(d("2026-12-19").weekday(), 5, "Saturday");
        assert_eq!(d("2026-12-20").weekday(), 6, "Sunday");
        assert_eq!(d("2026-12-21").weekday(), 0, "Monday");
        assert!(d("2026-12-19").is_weekend() && !d("2026-12-18").is_weekend());
        assert_eq!(d("2000-02-29").weekday(), 1, "Tuesday");
    }

    #[test]
    fn clamping() {
        assert_eq!(Date::clamped(2026, 2, 31), Some(d("2026-02-28")));
        assert_eq!(Date::clamped(2028, 2, 30), Some(d("2028-02-29")));
        assert_eq!(Date::clamped(2026, 4, 31), Some(d("2026-04-30")));
        assert_eq!(Date::clamped(2026, 13, 1), None);
    }

    #[test]
    fn today_must_match_the_clock_within_a_day() {
        let utc = d("2026-12-19");
        // UTC+14 (Kiritimati) is already tomorrow; UTC−11 (Pago Pago) is still yesterday.
        assert_eq!(
            check_today_against("2026-12-20", utc).unwrap(),
            d("2026-12-20")
        );
        assert_eq!(
            check_today_against("2026-12-18", utc).unwrap(),
            d("2026-12-18")
        );
        assert!(check_today_against("2026-12-21", utc).is_err());
        assert!(check_today_against("2026-12-17", utc).is_err());
        assert!(check_today_against("2026-12-32", utc).is_err());
        // Across a year boundary.
        assert!(check_today_against("2027-01-01", d("2026-12-31")).is_ok());
        assert!(check_today_against("2026-12-31", d("2027-01-01")).is_ok());
        // The real clock agrees with itself.
        assert!(check_today(&utc_today().to_string()).is_ok());
    }
}
