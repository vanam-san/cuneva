//! Ledger data exchanged with the frontend. Money is integer minor units ([`Money`]); rates are
//! exact decimal strings ([`Rate`]); IDs are UUID strings; dates are `YYYY-MM-DD`.

use serde::{Deserialize, Serialize};

use crate::money::{Money, Rate};

// ------------------------------------------------------------------------------- meta

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaInfo {
    pub db_id: String,
    pub schema_version: i64,
    pub created_at: String,
    pub created_on_platform: String,
}

// ------------------------------------------------------------------------- currencies

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Currency {
    pub code: String,
    pub name: String,
    pub symbol: String,
    pub decimals: u8,
    pub enabled: bool,
    pub is_base: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeRate {
    pub id: String,
    pub from_currency: String,
    pub to_currency: String,
    pub date: String,
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeRateInput {
    pub from_currency: String,
    /// Defaults to the base currency.
    #[serde(default)]
    pub to_currency: Option<String>,
    pub date: String,
    pub rate: Rate,
}

/// How a rate in effect was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RateSource {
    /// Saved for this pair of currencies.
    Direct,
    /// Saved the other way round and inverted.
    Inverse,
    /// Worked out through the base currency (EUR→INR and USD→INR give EUR→USD).
    Cross,
}

/// The rate to prefill for a pair of currencies on a date.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateInEffect {
    pub from_currency: String,
    pub to_currency: String,
    pub rate: Rate,
    /// The day the (oldest) saved rate it comes from is for.
    pub date: String,
    pub source: RateSource,
}

// --------------------------------------------------------------------------- accounts

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Cash,
    Checking,
    Savings,
    /// Money set aside for emergencies (runway). Always off budget.
    EmergencyFund,
    CreditCard,
    Loan,
    Investment,
    Asset,
    Other,
}

impl AccountType {
    pub const ALL: [AccountType; 9] = [
        Self::Cash,
        Self::Checking,
        Self::Savings,
        Self::EmergencyFund,
        Self::CreditCard,
        Self::Loan,
        Self::Investment,
        Self::Asset,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cash => "cash",
            Self::Checking => "checking",
            Self::Savings => "savings",
            Self::EmergencyFund => "emergency_fund",
            Self::CreditCard => "credit_card",
            Self::Loan => "loan",
            Self::Investment => "investment",
            Self::Asset => "asset",
            Self::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    /// Credit cards and loans are liabilities; everything else counts as an asset.
    pub fn is_liability(self) -> bool {
        matches!(self, Self::CreditCard | Self::Loan)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub account_type: AccountType,
    pub currency: String,
    pub on_budget: bool,
    pub opening_balance: Money,
    pub opening_date: String,
    pub archived: bool,
    pub sort_order: i64,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountInput {
    pub name: String,
    #[serde(rename = "type")]
    pub account_type: AccountType,
    pub currency: String,
    pub on_budget: bool,
    #[serde(default)]
    pub opening_balance: Money,
    pub opening_date: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub sort_order: i64,
}

// ------------------------------------------------------------------------- categories

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CategoryKind {
    Expense,
    Income,
}

impl CategoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expense => "expense",
            Self::Income => "income",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "expense" => Some(Self::Expense),
            "income" => Some(Self::Income),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroup {
    pub id: String,
    pub name: String,
    pub kind: CategoryKind,
    pub hidden: bool,
    pub sort_order: i64,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub group_id: String,
    pub name: String,
    pub hidden: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroupInput {
    pub name: String,
    pub kind: CategoryKind,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInput {
    pub group_id: String,
    pub name: String,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub sort_order: i64,
}

// ----------------------------------------------------------------------- payees, tags

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Payee {
    pub id: String,
    pub name: String,
    pub default_category_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PayeeInput {
    pub name: String,
    #[serde(default)]
    pub default_category_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TagInput {
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
}

// ----------------------------------------------------------------------- transactions

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClearedState {
    #[default]
    Uncleared,
    Cleared,
    Reconciled,
}

impl ClearedState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uncleared => "uncleared",
            Self::Cleared => "cleared",
            Self::Reconciled => "reconciled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "uncleared" => Some(Self::Uncleared),
            "cleared" => Some(Self::Cleared),
            "reconciled" => Some(Self::Reconciled),
            _ => None,
        }
    }
}

/// The amount as entered in another currency, and the rate used to convert it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForeignAmount {
    pub amount: Money,
    pub currency: String,
    pub rate: Rate,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub id: String,
    pub amount: Money,
    pub category_id: Option<String>,
    pub payee_id: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitInput {
    pub amount: Money,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: String,
    pub account_id: String,
    pub date: String,
    /// Signed minor units in the account's currency: negative is money out.
    pub amount: Money,
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub notes: String,
    pub cleared: ClearedState,
    pub transfer_id: Option<String>,
    /// The account on the other side of a transfer.
    pub transfer_account_id: Option<String>,
    pub schedule_id: Option<String>,
    pub import_batch_id: Option<String>,
    pub foreign: Option<ForeignAmount>,
    pub tag_ids: Vec<String>,
    /// The parts of a split; empty when the transaction is not split.
    pub splits: Vec<Split>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionInput {
    pub account_id: String,
    pub date: String,
    pub amount: Money,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub cleared: ClearedState,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    /// Two or more parts that sum to `amount`, or empty for a plain transaction.
    #[serde(default)]
    pub splits: Vec<SplitInput>,
    #[serde(default)]
    pub foreign: Option<ForeignAmount>,
    #[serde(default)]
    pub schedule_id: Option<String>,
}

/// Money moving from one account to another. `amount` is positive, in the source account's
/// currency. Between currencies, give `to_amount`, `rate`, or both (they must agree).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferInput {
    pub from_account_id: String,
    pub to_account_id: String,
    pub date: String,
    pub amount: Money,
    #[serde(default)]
    pub to_amount: Option<Money>,
    #[serde(default)]
    pub rate: Option<Rate>,
    #[serde(default)]
    pub payee_id: Option<String>,
    /// Allowed only when exactly one side is on budget; it is stored on that side.
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub cleared: ClearedState,
    #[serde(default)]
    pub tag_ids: Vec<String>,
    /// The schedule that posted it, if any.
    #[serde(default)]
    pub schedule_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TransactionFilter {
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub payee_id: Option<String>,
    pub tag_id: Option<String>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    /// Matched against notes and payee names, case-insensitively.
    pub search: Option<String>,
    /// Signed bounds on the amount, inclusive.
    pub min_amount: Option<Money>,
    pub max_amount: Option<Money>,
    pub cleared: Option<ClearedState>,
    pub import_batch_id: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
    /// Keyset paging: rows strictly after this one in the list order (newest first).
    pub before: Option<PageCursor>,
}

/// A position in the transaction list: the last row of the previous page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCursor {
    pub date: String,
    pub id: String,
}

/// Totals of the transactions matching a filter, for one currency. Transfers are kept apart
/// from income and expense.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionSummary {
    pub currency: String,
    pub count: i64,
    /// Money in, transfers excluded (positive).
    pub income: Money,
    /// Money out, transfers excluded (negative).
    pub expense: Money,
    /// Net of transfer sides.
    pub transfers: Money,
}

/// One change applied to several transactions. Only the fields given are changed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BulkUpdate {
    pub ids: Vec<String>,
    /// Set this category (plain transactions only; transfers and splits are skipped).
    pub category_id: Option<String>,
    /// Remove the category (plain transactions only).
    pub clear_category: bool,
    pub payee_id: Option<String>,
    pub clear_payee: bool,
    pub cleared: Option<ClearedState>,
    pub add_tag_ids: Vec<String>,
    pub remove_tag_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkResult {
    /// Transactions changed (or deleted).
    pub changed: u32,
    /// Transactions where a requested change does not apply (for example a category on a
    /// transfer) or that no longer exist.
    pub skipped: u32,
}

/// Reconcile an account against a statement: when the cleared balance on `statement_date`
/// equals `statement_balance`, every cleared transaction up to that date becomes reconciled.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileInput {
    pub account_id: String,
    pub statement_date: String,
    pub statement_balance: Money,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileResult {
    pub reconciled: u32,
    pub cleared_balance: Money,
}

/// Merge `source_ids` into `target_id`: their transactions, schedules and rules move to the
/// target, then they are deleted.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PayeeMergeInput {
    pub target_id: String,
    pub source_ids: Vec<String>,
}

// ---------------------------------------------------------------------------- budget

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetEntry {
    /// `YYYY-MM`
    pub month: String,
    pub category_id: String,
    /// Minor units of the base currency.
    pub assigned: Money,
    pub rollover: bool,
}

// ----------------------------------------------------------------------------- rules

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextOp {
    Is,
    Contains,
    StartsWith,
    EndsWith,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AmountOp {
    Eq,
    Lt,
    Lte,
    Gt,
    Gte,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "field",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RuleCondition {
    Payee {
        op: TextOp,
        value: String,
    },
    Notes {
        op: TextOp,
        value: String,
    },
    /// With a direction, `value` (zero or more) is compared with the size of the amount;
    /// without one, with the signed amount (as rules made before Phase 6 were saved).
    Amount {
        op: AmountOp,
        value: Money,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direction: Option<AmountDirection>,
    },
    Account {
        account_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AmountDirection {
    /// Money out.
    Expense,
    /// Money in.
    Income,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RuleAction {
    SetCategory { category_id: String },
    SetPayee { payee_id: String },
    AddTags { tag_ids: Vec<String> },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchMode {
    #[default]
    All,
    Any,
}

impl MatchMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Any => "any",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub enabled: bool,
    pub match_mode: MatchMode,
    pub conditions: Vec<RuleCondition>,
    pub actions: Vec<RuleAction>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInput {
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub match_mode: MatchMode,
    pub conditions: Vec<RuleCondition>,
    pub actions: Vec<RuleAction>,
}

fn yes() -> bool {
    true
}

// ------------------------------------------------------------------------- schedules

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrequencyUnit {
    Day,
    Week,
    Month,
    Year,
}

/// Every `interval` units. For monthly and yearly schedules `month_day` pins the day of the
/// month (1–31, or -1 for the last day); otherwise the start date's day is used.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Frequency {
    pub unit: FrequencyUnit,
    pub interval: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_day: Option<i8>,
    /// Move a date that falls on a weekend to the Friday before or the Monday after (D21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekend: Option<WeekendShift>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeekendShift {
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub account_id: String,
    pub transfer_account_id: Option<String>,
    pub amount: Money,
    pub payee_id: Option<String>,
    pub category_id: Option<String>,
    pub notes: String,
    pub frequency: Frequency,
    pub start_date: String,
    pub end_date: Option<String>,
    pub next_date: Option<String>,
    pub auto_post: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleInput {
    pub name: String,
    pub account_id: String,
    #[serde(default)]
    pub transfer_account_id: Option<String>,
    pub amount: Money,
    #[serde(default)]
    pub payee_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub notes: String,
    pub frequency: Frequency,
    pub start_date: String,
    #[serde(default)]
    pub end_date: Option<String>,
    /// Defaults to `start_date`.
    #[serde(default)]
    pub next_date: Option<String>,
    #[serde(default)]
    pub auto_post: bool,
    #[serde(default = "yes")]
    pub active: bool,
}

// -------------------------------------------------------------------------- balances

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBalance {
    pub account_id: String,
    pub currency: String,
    /// Opening balance plus every transaction.
    pub balance: Money,
    /// Opening balance plus cleared and reconciled transactions.
    pub cleared_balance: Money,
    pub transaction_count: i64,
}

/// Totals for one currency, in that currency (conversion to the base currency is Phase 7).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyTotal {
    pub currency: String,
    /// Sum of balances of asset accounts.
    pub assets: Money,
    /// Sum of balances of credit-card and loan accounts (usually negative).
    pub liabilities: Money,
    /// `assets + liabilities`.
    pub net: Money,
}
