//! Pure, unit-tested logic with no database or platform code: calendar dates, schedule
//! recurrence, rule matching, currency conversion and the envelope budget. The database side
//! lives in `database/repo`.

pub mod alert_plan;
pub mod budget;
pub mod dates;
pub mod fx;
pub mod recurrence;
pub mod rules;
