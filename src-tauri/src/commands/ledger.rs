//! Ledger commands: the data file, currencies and rates, accounts, categories, payees, tags,
//! transactions and balances. Every command runs off the main thread (`async`) and returns
//! typed data; none accepts SQL. Each reaches the data through `Vault::conn`, which refuses
//! with `Locked` until the app is unlocked.

use tauri::State;

use crate::access::Vault;
use crate::database::repo::{
    accounts, balances, categories, currencies, meta, payees, rules, tags, transactions,
};
use crate::error::AppResult;
use crate::models::{
    Account, AccountBalance, AccountInput, BulkResult, BulkUpdate, Category, CategoryGroup,
    CategoryGroupInput, CategoryInput, Currency, CurrencyTotal, ExchangeRate, ExchangeRateInput,
    MetaInfo, Payee, PayeeInput, PayeeMergeInput, RateInEffect, ReconcileInput, ReconcileResult,
    Tag, TagInput, Transaction, TransactionFilter, TransactionInput, TransactionSummary,
    TransferInput,
};

type Db<'a> = State<'a, Vault>;

// ------------------------------------------------------------------------- data file

#[tauri::command(async)]
pub fn meta_info(db: Db<'_>) -> AppResult<MetaInfo> {
    meta::info(&*db.conn()?)
}

// ----------------------------------------------------------------- currencies, rates

#[tauri::command(async)]
pub fn currency_list(db: Db<'_>) -> AppResult<Vec<Currency>> {
    currencies::list(&*db.conn()?)
}

#[tauri::command(async)]
pub fn currency_set_enabled(db: Db<'_>, code: String, enabled: bool) -> AppResult<Currency> {
    currencies::set_enabled(&*db.conn()?, &code, enabled)
}

#[tauri::command(async)]
pub fn currency_set_base(db: Db<'_>, code: String) -> AppResult<Currency> {
    currencies::set_base(&mut *db.conn()?, &code)
}

#[tauri::command(async)]
pub fn rate_list(db: Db<'_>, from_currency: Option<String>) -> AppResult<Vec<ExchangeRate>> {
    currencies::list_rates(&*db.conn()?, from_currency.as_deref())
}

#[tauri::command(async)]
pub fn rate_set(db: Db<'_>, input: ExchangeRateInput) -> AppResult<ExchangeRate> {
    currencies::set_rate(&mut *db.conn()?, &input)
}

#[tauri::command(async)]
pub fn rate_delete(db: Db<'_>, id: String) -> AppResult<()> {
    currencies::delete_rate(&*db.conn()?, &id)
}

#[tauri::command(async)]
pub fn rate_find(
    db: Db<'_>,
    from_currency: String,
    to_currency: String,
    date: String,
) -> AppResult<Option<ExchangeRate>> {
    currencies::find_rate(&*db.conn()?, &from_currency, &to_currency, &date)
}

/// The rate to prefill for a pair of currencies on a date: saved, inverted or through the base.
#[tauri::command(async)]
pub fn rate_in_effect(
    db: Db<'_>,
    from_currency: String,
    to_currency: String,
    date: String,
) -> AppResult<Option<RateInEffect>> {
    currencies::rate_in_effect(&*db.conn()?, &from_currency, &to_currency, &date)
}

// -------------------------------------------------------------------------- accounts

#[tauri::command(async)]
pub fn account_list(db: Db<'_>, include_archived: bool) -> AppResult<Vec<Account>> {
    accounts::list(&*db.conn()?, include_archived)
}

#[tauri::command(async)]
pub fn account_create(db: Db<'_>, input: AccountInput) -> AppResult<Account> {
    accounts::create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn account_update(db: Db<'_>, id: String, input: AccountInput) -> AppResult<Account> {
    accounts::update(&mut *db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn account_set_archived(db: Db<'_>, id: String, archived: bool) -> AppResult<Account> {
    accounts::set_archived(&*db.conn()?, &id, archived)
}

#[tauri::command(async)]
pub fn account_delete(db: Db<'_>, id: String) -> AppResult<()> {
    accounts::delete(&*db.conn()?, &id)
}

// ------------------------------------------------------------------------ categories

#[tauri::command(async)]
pub fn category_tree(db: Db<'_>) -> AppResult<Vec<CategoryGroup>> {
    categories::tree(&*db.conn()?)
}

#[tauri::command(async)]
pub fn category_group_create(db: Db<'_>, input: CategoryGroupInput) -> AppResult<CategoryGroup> {
    categories::create_group(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn category_group_update(
    db: Db<'_>,
    id: String,
    input: CategoryGroupInput,
) -> AppResult<CategoryGroup> {
    categories::update_group(&*db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn category_group_delete(db: Db<'_>, id: String) -> AppResult<()> {
    categories::delete_group(&*db.conn()?, &id)
}

#[tauri::command(async)]
pub fn category_create(db: Db<'_>, input: CategoryInput) -> AppResult<Category> {
    categories::create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn category_update(db: Db<'_>, id: String, input: CategoryInput) -> AppResult<Category> {
    categories::update(&*db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn category_delete(db: Db<'_>, id: String) -> AppResult<()> {
    categories::delete(&*db.conn()?, &id)
}

// ---------------------------------------------------------------------- payees, tags

#[tauri::command(async)]
pub fn payee_list(db: Db<'_>) -> AppResult<Vec<Payee>> {
    payees::list(&*db.conn()?)
}

#[tauri::command(async)]
pub fn payee_create(db: Db<'_>, input: PayeeInput) -> AppResult<Payee> {
    payees::create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn payee_update(db: Db<'_>, id: String, input: PayeeInput) -> AppResult<Payee> {
    payees::update(&*db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn payee_delete(db: Db<'_>, id: String) -> AppResult<()> {
    payees::delete(&*db.conn()?, &id)
}

#[tauri::command(async)]
pub fn tag_list(db: Db<'_>) -> AppResult<Vec<Tag>> {
    tags::list(&*db.conn()?)
}

#[tauri::command(async)]
pub fn tag_create(db: Db<'_>, input: TagInput) -> AppResult<Tag> {
    tags::create(&*db.conn()?, &input)
}

#[tauri::command(async)]
pub fn tag_update(db: Db<'_>, id: String, input: TagInput) -> AppResult<Tag> {
    tags::update(&*db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn tag_delete(db: Db<'_>, id: String) -> AppResult<()> {
    tags::delete(&*db.conn()?, &id)
}

// ---------------------------------------------------------------------- transactions

#[tauri::command(async)]
pub fn transaction_list(db: Db<'_>, filter: TransactionFilter) -> AppResult<Vec<Transaction>> {
    transactions::list(&*db.conn()?, &filter)
}

#[tauri::command(async)]
pub fn transaction_get(db: Db<'_>, id: String) -> AppResult<Transaction> {
    transactions::get(&*db.conn()?, &id)
}

/// Create a transaction. Rules fill an empty payee or category and add tags first.
#[tauri::command(async)]
pub fn transaction_create(db: Db<'_>, mut input: TransactionInput) -> AppResult<Transaction> {
    let mut conn = db.conn()?;
    rules::fill_input(&conn, &mut input)?;
    transactions::create(&mut conn, &input)
}

#[tauri::command(async)]
pub fn transaction_update(
    db: Db<'_>,
    id: String,
    input: TransactionInput,
) -> AppResult<Transaction> {
    transactions::update(&mut *db.conn()?, &id, &input)
}

#[tauri::command(async)]
pub fn transaction_delete(db: Db<'_>, id: String) -> AppResult<()> {
    transactions::delete(&mut *db.conn()?, &id)
}

#[tauri::command(async)]
pub fn transfer_create(db: Db<'_>, input: TransferInput) -> AppResult<[Transaction; 2]> {
    transactions::create_transfer(&mut *db.conn()?, &input)
}

#[tauri::command(async)]
pub fn transfer_update(
    db: Db<'_>,
    transfer_id: String,
    input: TransferInput,
) -> AppResult<[Transaction; 2]> {
    transactions::update_transfer(&mut *db.conn()?, &transfer_id, &input)
}

#[tauri::command(async)]
pub fn transaction_summary(
    db: Db<'_>,
    filter: TransactionFilter,
) -> AppResult<Vec<TransactionSummary>> {
    transactions::summary(&*db.conn()?, &filter)
}

#[tauri::command(async)]
pub fn transaction_bulk_update(db: Db<'_>, change: BulkUpdate) -> AppResult<BulkResult> {
    transactions::bulk_update(&mut *db.conn()?, &change)
}

#[tauri::command(async)]
pub fn transaction_bulk_delete(db: Db<'_>, ids: Vec<String>) -> AppResult<BulkResult> {
    transactions::bulk_delete(&mut *db.conn()?, &ids)
}

#[tauri::command(async)]
pub fn account_reconcile(db: Db<'_>, input: ReconcileInput) -> AppResult<ReconcileResult> {
    transactions::reconcile(&mut *db.conn()?, &input)
}

#[tauri::command(async)]
pub fn payee_merge(db: Db<'_>, input: PayeeMergeInput) -> AppResult<Payee> {
    payees::merge(&mut *db.conn()?, &input)
}

#[tauri::command(async)]
pub fn payee_usual_category(db: Db<'_>, id: String) -> AppResult<Option<String>> {
    payees::usual_category(&*db.conn()?, &id)
}

// -------------------------------------------------------------------------- balances

#[tauri::command(async)]
pub fn balance_accounts(db: Db<'_>, as_of: Option<String>) -> AppResult<Vec<AccountBalance>> {
    balances::accounts(&*db.conn()?, as_of.as_deref())
}

#[tauri::command(async)]
pub fn balance_totals(db: Db<'_>, as_of: Option<String>) -> AppResult<Vec<CurrencyTotal>> {
    balances::totals(&*db.conn()?, as_of.as_deref())
}
