//! Row identifiers and calendar dates.
//!
//! IDs are UUIDv7 (time-ordered) in lowercase hyphenated form, made by the app so rows keep
//! their identity when a backup moves between devices. Dates are `YYYY-MM-DD` text and months
//! are `YYYY-MM`.

use uuid::Uuid;

use crate::error::{AppError, AppResult};

/// A new time-ordered UUIDv7, for example `0193b3c4-…`.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// Accept an ID from the frontend: any UUID in lowercase hyphenated form.
/// (Rows restored from another device may hold IDs of other UUID versions.)
pub fn check_id(id: &str, what: &str) -> AppResult<()> {
    match Uuid::try_parse(id) {
        Ok(uuid) if uuid.hyphenated().to_string() == id => Ok(()),
        _ => Err(AppError::Invalid(format!("{what} id “{id}” is not valid"))),
    }
}

/// Like [`check_id`] for an optional reference.
pub fn check_opt_id(id: Option<&str>, what: &str) -> AppResult<()> {
    id.map_or(Ok(()), |id| check_id(id, what))
}

/// Accept a calendar date `YYYY-MM-DD` between years 1900 and 2999.
pub fn check_date(date: &str, what: &str) -> AppResult<()> {
    let invalid = || AppError::Invalid(format!("{what} “{date}” is not a valid date (YYYY-MM-DD)"));
    let b = date.as_bytes();
    if !date.is_ascii() || b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(invalid());
    }
    let year = number(&date[0..4]).ok_or_else(invalid)?;
    let month = number(&date[5..7]).ok_or_else(invalid)?;
    let day = number(&date[8..10]).ok_or_else(invalid)?;
    if !(1900..=2999).contains(&year) || !(1..=12).contains(&month) {
        return Err(invalid());
    }
    if day < 1 || day > days_in_month(year, month) {
        return Err(invalid());
    }
    Ok(())
}

/// Accept a budget month `YYYY-MM`.
pub fn check_month(month: &str) -> AppResult<()> {
    if month.len() != 7 {
        return Err(AppError::Invalid(format!(
            "month “{month}” is not valid (YYYY-MM)"
        )));
    }
    check_date(&format!("{month}-01"), "month")
}

fn number(s: &str) -> Option<u32> {
    if s.bytes().all(|b| b.is_ascii_digit()) {
        s.parse().ok()
    } else {
        None
    }
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_ids_are_v7_and_ordered() {
        let a = new_id();
        let b = new_id();
        assert_eq!(a.len(), 36);
        assert_eq!(Uuid::parse_str(&a).unwrap().get_version_num(), 7);
        assert!(check_id(&a, "test").is_ok());
        assert!(a < b, "UUIDv7 sort by creation time");
    }

    #[test]
    fn id_check_rejects_other_forms() {
        let id = new_id();
        assert!(check_id(&id.to_uppercase(), "x").is_err());
        assert!(check_id(&id.replace('-', ""), "x").is_err());
        assert!(check_id("", "x").is_err());
        assert!(check_id("not-a-uuid", "x").is_err());
        assert!(check_id(&format!("{{{id}}}"), "x").is_err());
        assert!(check_opt_id(None, "x").is_ok());
    }

    #[test]
    fn dates_are_real_calendar_days() {
        for ok in [
            "2026-12-16",
            "2024-02-29",
            "2000-02-29",
            "1900-01-01",
            "2999-12-31",
        ] {
            assert!(check_date(ok, "date").is_ok(), "{ok}");
        }
        for bad in [
            "2026-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
            "2026-1-05",
            "26-01-05",
            "2026/01/05",
            "2026-01-05T00:00",
            "",
            "abcd-ef-gh",
            "1899-12-31",
        ] {
            assert!(check_date(bad, "date").is_err(), "{bad}");
        }
        assert!(check_month("2026-02").is_ok());
        assert!(check_month("2026-13").is_err());
        assert!(check_month("2026-2").is_err());
        assert!(check_month("2026-02-01").is_err());
    }
}
