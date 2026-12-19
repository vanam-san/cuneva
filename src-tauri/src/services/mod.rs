//! Pure, unit-tested logic with no database or platform code: calendar dates, schedule
//! recurrence and rule matching. The database side lives in `database/repo`.

pub mod dates;
pub mod recurrence;
pub mod rules;
