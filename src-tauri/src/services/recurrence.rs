//! The dates of a recurring schedule. Pure and unit-tested.
//!
//! Every date is the k-th step from the start date, never "the previous date plus a month",
//! so a schedule on the 31st stays on the 31st: Jan 31, Feb 28 (or 29), Mar 31, Apr 30.
//! A yearly Feb 29 falls on Feb 28 in years without one. The end date is included.
//!
//! A date of the series is its *nominal* date (what `next_date` stores). Its *due* date may
//! move off a weekend, when the schedule asks for it.

use super::dates::Date;
use crate::models::{Frequency, FrequencyUnit, WeekendShift};

/// Auto-post catches up at most this many missed dates per schedule in one run.
pub const CATCH_UP_LIMIT: usize = 366;

#[derive(Debug, Clone)]
pub struct Recurrence {
    unit: FrequencyUnit,
    interval: i64,
    month_day: Option<i8>,
    weekend: Option<WeekendShift>,
    start: Date,
    end: Option<Date>,
}

impl Recurrence {
    pub fn new(frequency: &Frequency, start: Date, end: Option<Date>) -> Recurrence {
        Recurrence {
            unit: frequency.unit,
            interval: i64::from(frequency.interval.max(1)),
            month_day: frequency.month_day,
            weekend: frequency.weekend,
            start,
            end,
        }
    }

    fn day_of(&self, year: i64, month: u32) -> Option<Date> {
        let day = match self.month_day {
            Some(-1) => 31,
            Some(d) => u32::from(d.unsigned_abs()),
            None => self.start.day(),
        };
        Date::clamped(year, month, day)
    }

    /// The k-th step of the series, before the start date is applied.
    fn nominal(&self, k: i64) -> Option<Date> {
        match self.unit {
            FrequencyUnit::Day => self.start.add_days(k.checked_mul(self.interval)?),
            FrequencyUnit::Week => self
                .start
                .add_days(k.checked_mul(self.interval)?.checked_mul(7)?),
            FrequencyUnit::Month => {
                let index = self.start.month_index() + k.checked_mul(self.interval)?;
                self.day_of(index.div_euclid(12), (index.rem_euclid(12) + 1) as u32)
            }
            FrequencyUnit::Year => self.day_of(
                self.start.year() + k.checked_mul(self.interval)?,
                self.start.month(),
            ),
        }
    }

    /// A step a little before the first one on or after `from`, so the search is short.
    fn estimate(&self, from: Date) -> i64 {
        let k = match self.unit {
            FrequencyUnit::Day => self.start.days_until(from) / self.interval,
            FrequencyUnit::Week => self.start.days_until(from) / (7 * self.interval),
            FrequencyUnit::Month => (from.month_index() - self.start.month_index()) / self.interval,
            FrequencyUnit::Year => (from.year() - self.start.year()) / self.interval,
        };
        (k - 1).max(0)
    }

    /// The first date of the series on or after `from` (and the start), or `None` when the
    /// series has ended by then.
    pub fn first_on_or_after(&self, from: Date) -> Option<Date> {
        let from = from.max(self.start);
        let mut k = self.estimate(from);
        loop {
            let date = self.nominal(k)?;
            if date >= from {
                return self.end.is_none_or(|end| date <= end).then_some(date);
            }
            k += 1;
        }
    }

    /// The date of the series after `date`, or `None` when it was the last one.
    pub fn next_after(&self, date: Date) -> Option<Date> {
        self.first_on_or_after(date.add_days(1)?)
    }

    /// The day a nominal date is due: moved to the Friday before or the Monday after a
    /// weekend when the schedule asks for it.
    pub fn due(&self, nominal: Date) -> Date {
        if !nominal.is_weekend() {
            return nominal;
        }
        let shift = match (self.weekend, nominal.weekday()) {
            (Some(WeekendShift::Before), 5) => -1,
            (Some(WeekendShift::Before), 6) => -2,
            (Some(WeekendShift::After), 5) => 2,
            (Some(WeekendShift::After), 6) => 1,
            _ => 0,
        };
        nominal.add_days(shift).unwrap_or(nominal)
    }

    /// Dates of the series from `next` on whose due date is on or before `until`, as
    /// `(nominal, due)` pairs, at most `limit` of them.
    pub fn dates_until(&self, next: Date, until: Date, limit: usize) -> Vec<(Date, Date)> {
        let mut out = Vec::new();
        let mut current = self.first_on_or_after(next);
        while let Some(nominal) = current {
            let due = self.due(nominal);
            if due > until || out.len() >= limit {
                break;
            }
            out.push((nominal, due));
            current = self.next_after(nominal);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        Date::parse(s).unwrap()
    }

    fn series(
        unit: FrequencyUnit,
        interval: u16,
        month_day: Option<i8>,
        start: &str,
        end: Option<&str>,
    ) -> Recurrence {
        Recurrence::new(
            &Frequency {
                unit,
                interval,
                month_day,
                weekend: None,
            },
            d(start),
            end.map(d),
        )
    }

    fn first(r: &Recurrence, n: usize) -> Vec<String> {
        r.dates_until(r.start, d("2999-12-31"), n)
            .into_iter()
            .map(|(nominal, _)| nominal.to_string())
            .collect()
    }

    #[test]
    fn monthly_on_the_31st_keeps_its_day() {
        let r = series(FrequencyUnit::Month, 1, None, "2026-01-31", None);
        assert_eq!(
            first(&r, 6),
            [
                "2026-01-31",
                "2026-02-28",
                "2026-03-31",
                "2026-04-30",
                "2026-05-31",
                "2026-06-30"
            ]
        );
        let leap = series(FrequencyUnit::Month, 1, None, "2028-01-31", None);
        assert_eq!(first(&leap, 3), ["2028-01-31", "2028-02-29", "2028-03-31"]);
    }

    #[test]
    fn last_day_of_the_month() {
        let r = series(FrequencyUnit::Month, 1, Some(-1), "2026-01-15", None);
        assert_eq!(
            first(&r, 4),
            ["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30"]
        );
        let r = series(FrequencyUnit::Month, 1, Some(-1), "2027-12-01", None);
        assert_eq!(first(&r, 3), ["2027-12-31", "2028-01-31", "2028-02-29"]);
    }

    #[test]
    fn pinned_days_29_30_31_in_every_month() {
        for (day, feb) in [(29, "2026-02-28"), (30, "2026-02-28"), (31, "2026-02-28")] {
            let r = series(FrequencyUnit::Month, 1, Some(day), "2026-01-01", None);
            let dates = first(&r, 12);
            assert_eq!(dates[1], feb, "day {day} in February");
            for (i, date) in dates.iter().enumerate() {
                let month = i as u32 + 1;
                let want = Date::clamped(2026, month, day as u32).unwrap().to_string();
                assert_eq!(date, &want, "day {day}, month {month}");
            }
        }
        let r = series(FrequencyUnit::Month, 1, Some(29), "2028-01-01", None);
        assert_eq!(first(&r, 2)[1], "2028-02-29");
    }

    #[test]
    fn pinned_day_before_the_start_day_begins_next_month() {
        let r = series(FrequencyUnit::Month, 1, Some(5), "2026-01-10", None);
        assert_eq!(first(&r, 2), ["2026-02-05", "2026-03-05"]);
    }

    #[test]
    fn every_three_months_and_every_two_weeks() {
        let r = series(FrequencyUnit::Month, 3, None, "2026-11-30", None);
        assert_eq!(first(&r, 3), ["2026-11-30", "2027-02-28", "2027-05-30"]);
        let r = series(FrequencyUnit::Week, 2, None, "2026-12-21", None);
        assert_eq!(first(&r, 3), ["2026-12-21", "2027-01-04", "2027-01-18"]);
        let r = series(FrequencyUnit::Day, 10, None, "2026-12-25", None);
        assert_eq!(first(&r, 2), ["2026-12-25", "2027-01-04"]);
    }

    #[test]
    fn yearly_on_february_29() {
        let r = series(FrequencyUnit::Year, 1, None, "2024-02-29", None);
        assert_eq!(
            first(&r, 5),
            [
                "2024-02-29",
                "2025-02-28",
                "2026-02-28",
                "2027-02-28",
                "2028-02-29"
            ]
        );
        // 2100 is not a leap year; 2000 was.
        let r = series(FrequencyUnit::Year, 4, None, "2096-02-29", None);
        assert_eq!(first(&r, 3), ["2096-02-29", "2100-02-28", "2104-02-29"]);
        let r = series(FrequencyUnit::Year, 100, None, "1900-02-28", None);
        assert_eq!(first(&r, 2), ["1900-02-28", "2000-02-28"]);
        let r = series(FrequencyUnit::Year, 1, Some(-1), "2027-02-01", None);
        assert_eq!(first(&r, 2), ["2027-02-28", "2028-02-29"]);
    }

    #[test]
    fn end_date_is_included() {
        let r = series(
            FrequencyUnit::Month,
            1,
            None,
            "2026-01-31",
            Some("2026-03-31"),
        );
        assert_eq!(first(&r, 10), ["2026-01-31", "2026-02-28", "2026-03-31"]);
        assert_eq!(r.next_after(d("2026-03-31")), None, "ended");
        let r = series(
            FrequencyUnit::Month,
            1,
            None,
            "2026-01-31",
            Some("2026-03-30"),
        );
        assert_eq!(first(&r, 10), ["2026-01-31", "2026-02-28"]);
    }

    #[test]
    fn next_after_and_snapping() {
        let r = series(FrequencyUnit::Month, 1, None, "2026-01-31", None);
        assert_eq!(r.next_after(d("2026-01-31")), Some(d("2026-02-28")));
        assert_eq!(r.next_after(d("2026-02-28")), Some(d("2026-03-31")));
        assert_eq!(
            r.first_on_or_after(d("2026-03-01")),
            Some(d("2026-03-31")),
            "a date off the series snaps forward"
        );
        assert_eq!(
            r.first_on_or_after(d("2025-01-01")),
            Some(d("2026-01-31")),
            "never before the start"
        );
        // Far in the future the search stays short and correct.
        assert_eq!(r.first_on_or_after(d("2900-02-01")), Some(d("2900-02-28")));
        let end = series(FrequencyUnit::Month, 1, None, "2999-11-30", None);
        assert_eq!(end.next_after(d("2999-12-30")), None, "past the last year");
    }

    #[test]
    fn weekend_shift() {
        let mut r = series(FrequencyUnit::Month, 1, None, "2026-12-19", None);
        assert_eq!(d("2026-12-19").weekday(), 5);
        assert_eq!(r.due(d("2026-12-19")), d("2026-12-19"), "no shift asked");
        r.weekend = Some(WeekendShift::Before);
        assert_eq!(r.due(d("2026-12-19")), d("2026-12-18"), "Saturday → Friday");
        assert_eq!(r.due(d("2026-12-20")), d("2026-12-18"), "Sunday → Friday");
        assert_eq!(r.due(d("2026-12-21")), d("2026-12-21"), "Monday stays");
        r.weekend = Some(WeekendShift::After);
        assert_eq!(r.due(d("2026-12-19")), d("2026-12-21"), "Saturday → Monday");
        assert_eq!(r.due(d("2026-12-20")), d("2026-12-21"), "Sunday → Monday");
        // The next date is still counted from the nominal date.
        assert_eq!(r.next_after(d("2026-12-19")), Some(d("2027-01-19")));
        // A shift may cross a month end: Sat 2027-01-30 … Sun 2027-01-31 → Mon Feb 1.
        assert_eq!(r.due(d("2027-01-31")), d("2027-02-01"));
    }

    #[derive(serde::Deserialize)]
    struct RecurrenceCase {
        name: String,
        frequency: Frequency,
        start: String,
        #[serde(default)]
        end: Option<String>,
        expect: Vec<String>,
    }

    #[derive(serde::Deserialize)]
    struct WeekendCase {
        shift: WeekendShift,
        date: String,
        due: String,
    }

    #[derive(serde::Deserialize)]
    struct Cases {
        recurrence: Vec<RecurrenceCase>,
        weekend: Vec<WeekendCase>,
    }

    #[test]
    fn shared_cases() {
        let cases: Cases = serde_json::from_str(include_str!(
            "../../tests/fixtures/rules-schedules-cases.json"
        ))
        .unwrap();
        for c in &cases.recurrence {
            let r = Recurrence::new(&c.frequency, d(&c.start), c.end.as_deref().map(d));
            let got = first(&r, c.expect.len());
            assert_eq!(got, c.expect, "{}", c.name);
            if c.end.is_some() {
                assert_eq!(first(&r, 99), c.expect, "{}: nothing after the end", c.name);
            }
        }
        for c in &cases.weekend {
            let r = Recurrence::new(
                &Frequency {
                    unit: FrequencyUnit::Month,
                    interval: 1,
                    month_day: None,
                    weekend: Some(c.shift),
                },
                d(&c.date),
                None,
            );
            assert_eq!(r.due(d(&c.date)), d(&c.due), "{:?} {}", c.shift, c.date);
        }
    }

    #[test]
    fn catch_up_is_capped() {
        let r = series(FrequencyUnit::Day, 1, None, "2025-11-01", None);
        let missed = r.dates_until(d("2025-11-01"), d("2026-12-19"), CATCH_UP_LIMIT);
        assert_eq!(missed.len(), CATCH_UP_LIMIT);
        assert_eq!(missed[0].0, d("2025-11-01"));
        let few = r.dates_until(d("2026-12-17"), d("2026-12-19"), CATCH_UP_LIMIT);
        assert_eq!(few.len(), 3, "17, 18 and 19 December");
    }
}
