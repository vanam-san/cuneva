//! Report export to Excel (Phase 8): the view on the Reports page as a one-sheet workbook, with
//! the same columns as its CSV export. Amounts are numbers with the base currency's decimal
//! places, dates are Excel dates and months are Excel dates shown as `yyyy-mm`.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Deserialize;

use super::xlsx::{self, Cell};
use crate::database::repo::reports::Report;
use crate::error::AppResult;
use crate::money::Money;

/// The views of the Reports page (ReportsPage.vue `View`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportView {
    Spending,
    Flow,
    Cash,
    Worth,
    Trends,
}

impl ReportView {
    pub fn title(self) -> &'static str {
        match self {
            Self::Spending => "Spending",
            Self::Flow => "Income vs expense",
            Self::Cash => "Cash flow",
            Self::Worth => "Net worth",
            Self::Trends => "Trends",
        }
    }
}

pub const UNCATEGORISED: &str = "Uncategorised";

/// Every category's name by id (hidden ones too: old transactions may use them).
pub fn category_names(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT id, name FROM categories")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The sheet's header and rows for `view`. Rows come in the report's own order.
pub fn sheet(
    report: &Report,
    view: ReportView,
    names: &HashMap<String, String>,
) -> (Vec<String>, Vec<Vec<Cell>>) {
    let cur = &report.currency;
    let money = |m: Money| Cell::Number(m.format(report.decimals), report.decimals);
    let category = |id: &Option<String>| {
        Cell::Text(match id {
            Some(id) => names.get(id).cloned().unwrap_or_else(|| id.clone()),
            None => UNCATEGORISED.to_string(),
        })
    };
    match view {
        ReportView::Spending => (
            vec!["Category".into(), format!("Spent ({cur})")],
            report
                .spending
                .iter()
                .map(|s| vec![category(&s.category_id), money(s.amount)])
                .collect(),
        ),
        ReportView::Worth => (
            vec![
                "Date".into(),
                format!("Assets ({cur})"),
                format!("Debts ({cur})"),
                format!("Net worth ({cur})"),
            ],
            report
                .net_worth
                .iter()
                .map(|p| {
                    vec![
                        Cell::Date(p.date.clone()),
                        money(p.assets),
                        money(p.liabilities),
                        money(p.net),
                    ]
                })
                .collect(),
        ),
        ReportView::Trends => (
            vec!["Month".into(), "Category".into(), format!("Spent ({cur})")],
            report
                .trends
                .iter()
                .map(|t| {
                    vec![
                        Cell::Month(t.month.clone()),
                        category(&t.category_id),
                        money(t.amount),
                    ]
                })
                .collect(),
        ),
        ReportView::Flow | ReportView::Cash => (
            vec![
                "Month".into(),
                format!("Income ({cur})"),
                format!("Expense ({cur})"),
                format!("Net ({cur})"),
            ],
            report
                .months
                .iter()
                .map(|m| {
                    vec![
                        Cell::Month(m.month.clone()),
                        money(m.income),
                        money(m.expense),
                        money(m.net),
                    ]
                })
                .collect(),
        ),
    }
}

/// The workbook for `view`, and how many data rows it has.
pub fn workbook(
    report: &Report,
    view: ReportView,
    names: &HashMap<String, String>,
) -> AppResult<(Vec<u8>, usize)> {
    let (header, rows) = sheet(report, view, names);
    let header: Vec<&str> = header.iter().map(String::as_str).collect();
    let bytes = xlsx::workbook(view.title(), &header, &rows)?;
    Ok((bytes, rows.len()))
}
