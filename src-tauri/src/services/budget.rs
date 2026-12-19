//! Envelope budget maths (PROJECT_SHEET §4, D3, D22). Pure: the database side gathers the
//! amounts (in the base currency) and this module works out every month up to the one shown.
//!
//! For each expense category and month:
//! * **carried** = last month's *available* when last month's rollover was on, else 0;
//! * **available** = carried + assigned + activity (activity is negative for spending).
//!
//! And for the month as a whole:
//! * **To budget** = last month's To budget + what last month gave back + income − assigned.
//!   A category whose rollover is off gives its leftover back to To budget the next month, and
//!   an overspend is taken from it (D22). With rollover on, the category keeps both.
//!
//! So no money appears or disappears: the sum of every *available* plus *To budget* always
//! equals all income so far plus all activity so far.
//!
//! A category's rollover setting comes from its latest budget row on or before the month, and
//! is on when it has none (the column default).
//!
//! The same cases run in Rust and in Vitest (`tests/fixtures/budget-cases.json`), so the
//! browser preview computes exactly what the app does.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::money::Money;

/// The amounts of one month, in minor units of the base currency.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthInput {
    /// Money that came in to be budgeted: income categories and starting balances.
    #[serde(default)]
    pub income: Money,
    /// Category id → amount assigned this month (rows of `budget_months`).
    #[serde(default)]
    pub assigned: BTreeMap<String, Money>,
    /// Category id → rollover flag, where a budget row for this month says so.
    #[serde(default)]
    pub rollover: BTreeMap<String, bool>,
    /// Expense category id → the sum of its transactions this month.
    #[serde(default)]
    pub activity: BTreeMap<String, Money>,
}

/// One expense category in the month shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetLine {
    pub category_id: String,
    pub carried: Money,
    pub assigned: Money,
    pub activity: Money,
    pub available: Money,
    /// Whether what is left (or overspent) stays with the category next month.
    pub rollover: bool,
}

/// The month shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetMonth {
    pub month: String,
    /// To budget carried in from last month, leftovers and overspending given back included.
    pub carried_to_budget: Money,
    pub income: Money,
    pub assigned: Money,
    pub activity: Money,
    pub available: Money,
    pub to_budget: Money,
    /// Expense categories with less than nothing available.
    pub overspent: u32,
    pub lines: Vec<BudgetLine>,
}

/// `YYYY-MM` → months since year 0, and back.
fn month_index(month: &str) -> AppResult<i64> {
    let bad = || AppError::Invalid(format!("month “{month}” is not valid (YYYY-MM)"));
    let (y, m) = month.split_once('-').ok_or_else(bad)?;
    let (y, m): (i64, i64) = (y.parse().map_err(|_| bad())?, m.parse().map_err(|_| bad())?);
    if month.len() != 7 || !(1..=12).contains(&m) {
        return Err(bad());
    }
    Ok(y * 12 + m - 1)
}

fn month_text(index: i64) -> String {
    format!(
        "{:04}-{:02}",
        index.div_euclid(12),
        index.rem_euclid(12) + 1
    )
}

/// The month before `month` (`YYYY-MM`).
pub fn previous_month(month: &str) -> AppResult<String> {
    Ok(month_text(month_index(month)? - 1))
}

/// Work out `target` from every month in `months` up to it. `expense_categories` lists the
/// expense categories to show (hidden ones included; the screen decides what to show).
/// Activity in a category that is not listed is ignored.
pub fn compute(
    expense_categories: &[String],
    months: &BTreeMap<String, MonthInput>,
    target: &str,
) -> AppResult<BudgetMonth> {
    let target_index = month_index(target)?;
    let first = months
        .keys()
        .map(|m| month_index(m))
        .collect::<AppResult<Vec<_>>>()?
        .into_iter()
        .min()
        .unwrap_or(target_index)
        .min(target_index);
    let known: BTreeSet<&str> = expense_categories.iter().map(String::as_str).collect();
    let empty = MonthInput::default();

    let mut available: BTreeMap<&str, Money> = known.iter().map(|c| (*c, Money::ZERO)).collect();
    let mut rollover: BTreeMap<&str, bool> = known.iter().map(|c| (*c, true)).collect();
    let mut to_budget = Money::ZERO;
    let mut result = None;

    for index in first..=target_index {
        let month = month_text(index);
        let input = months.get(&month).unwrap_or(&empty);
        // Carry last month's balances: kept by the category, or given back to To budget.
        let mut given_back = Money::ZERO;
        let mut carried: BTreeMap<&str, Money> = BTreeMap::new();
        for cat in &known {
            let last = available[cat];
            if rollover[cat] {
                carried.insert(cat, last);
            } else {
                carried.insert(cat, Money::ZERO);
                given_back = given_back.checked_add(last)?;
            }
        }
        // This month's rollover settings (inherited unless a row says otherwise).
        for (cat, on) in &input.rollover {
            if let Some(slot) = rollover.get_mut(cat.as_str()) {
                *slot = *on;
            }
        }
        let carried_to_budget = to_budget.checked_add(given_back)?;
        let mut assigned_total = Money::ZERO;
        let mut activity_total = Money::ZERO;
        let mut available_total = Money::ZERO;
        let mut overspent = 0;
        let mut lines = Vec::with_capacity(known.len());
        for cat in &known {
            let assigned = input.assigned.get(*cat).copied().unwrap_or_default();
            let activity = input.activity.get(*cat).copied().unwrap_or_default();
            let value = carried[cat].checked_add(assigned)?.checked_add(activity)?;
            available.insert(cat, value);
            assigned_total = assigned_total.checked_add(assigned)?;
            activity_total = activity_total.checked_add(activity)?;
            available_total = available_total.checked_add(value)?;
            if value.is_negative() {
                overspent += 1;
            }
            if index == target_index {
                lines.push(BudgetLine {
                    category_id: cat.to_string(),
                    carried: carried[cat],
                    assigned,
                    activity,
                    available: value,
                    rollover: rollover[cat],
                });
            }
        }
        // Assignments to categories that are not listed still leave To budget.
        for (cat, amount) in &input.assigned {
            if !known.contains(cat.as_str()) {
                assigned_total = assigned_total.checked_add(*amount)?;
            }
        }
        to_budget = carried_to_budget
            .checked_add(input.income)?
            .checked_sub(assigned_total)?;
        if index == target_index {
            result = Some(BudgetMonth {
                month: month.clone(),
                carried_to_budget,
                income: input.income,
                assigned: assigned_total,
                activity: activity_total,
                available: available_total,
                to_budget,
                overspent,
                lines,
            });
        }
    }
    result.ok_or_else(|| AppError::Invalid(format!("month “{target}” is not valid")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    const CASES: &str = include_str!("../../tests/fixtures/budget-cases.json");

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        name: String,
        categories: Vec<String>,
        months: BTreeMap<String, MonthInput>,
        target: String,
        expected: Expected,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Expected {
        to_budget: Money,
        carried_to_budget: Money,
        available: Money,
        overspent: u32,
        lines: BTreeMap<String, [i64; 4]>,
    }

    /// Hand-computed fixtures (the Phase 7 gate), shared with Vitest.
    #[test]
    fn hand_computed_cases() {
        let cases: Vec<Case> = serde_json::from_str(CASES).unwrap();
        assert!(cases.len() >= 6);
        for case in cases {
            let got = compute(&case.categories, &case.months, &case.target)
                .unwrap_or_else(|e| panic!("{}: {e}", case.name));
            assert_eq!(
                got.to_budget, case.expected.to_budget,
                "{}: To budget",
                case.name
            );
            assert_eq!(
                got.carried_to_budget, case.expected.carried_to_budget,
                "{}: carried To budget",
                case.name
            );
            assert_eq!(
                got.available, case.expected.available,
                "{}: available",
                case.name
            );
            assert_eq!(
                got.overspent, case.expected.overspent,
                "{}: overspent",
                case.name
            );
            for line in &got.lines {
                if let Some([carried, assigned, activity, available]) =
                    case.expected.lines.get(&line.category_id)
                {
                    assert_eq!(
                        [
                            line.carried.minor(),
                            line.assigned.minor(),
                            line.activity.minor(),
                            line.available.minor()
                        ],
                        [*carried, *assigned, *activity, *available],
                        "{}: {}",
                        case.name,
                        line.category_id
                    );
                }
            }
            // Conservation: every available plus To budget equals income plus activity so far.
            let mut flow = 0_i64;
            for (month, input) in &case.months {
                if month.as_str() <= case.target.as_str() {
                    flow += input.income.minor();
                    flow += input
                        .activity
                        .iter()
                        .filter(|(c, _)| case.categories.contains(c))
                        .map(|(_, a)| a.minor())
                        .sum::<i64>();
                    flow -= input
                        .assigned
                        .iter()
                        .filter(|(c, _)| !case.categories.contains(c))
                        .map(|(_, a)| a.minor())
                        .sum::<i64>();
                }
            }
            assert_eq!(
                got.available.minor() + got.to_budget.minor(),
                flow,
                "{}: money is conserved",
                case.name
            );
        }
    }

    #[test]
    fn months_are_checked_and_stepped() {
        assert_eq!(previous_month("2026-01").unwrap(), "2025-12");
        assert_eq!(previous_month("2026-03").unwrap(), "2026-02");
        assert!(previous_month("2026-13").is_err());
        assert!(previous_month("26-01").is_err());
        assert!(compute(&[], &BTreeMap::new(), "2026-1").is_err());
        let empty = compute(&["a".into()], &BTreeMap::new(), "2026-05").unwrap();
        assert_eq!(empty.to_budget, Money::ZERO);
        assert_eq!(empty.lines.len(), 1);
    }
}
