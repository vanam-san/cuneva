/**
 * Ledger types mirroring `src-tauri/src/models/ledger.rs` (camelCase JSON).
 *
 * - Money (`amount`, `openingBalance`, …) is integer minor units in the row's currency.
 * - Rates are exact decimal strings such as `"83.2"`.
 * - IDs are UUID strings; dates are `YYYY-MM-DD`; budget months are `YYYY-MM`.
 */

export type Minor = number

export interface MetaInfo {
  dbId: string
  schemaVersion: number
  createdAt: string
  createdOnPlatform: string
}

export interface Currency {
  code: string
  name: string
  symbol: string
  decimals: number
  enabled: boolean
  isBase: boolean
}

export interface ExchangeRate {
  id: string
  fromCurrency: string
  toCurrency: string
  date: string
  rate: string
}

export interface ExchangeRateInput {
  fromCurrency: string
  /** Defaults to the base currency. */
  toCurrency?: string | null
  date: string
  rate: string
}

export type RateSource = 'direct' | 'inverse' | 'cross'

/** The rate to prefill for a pair of currencies on a date. */
export interface RateInEffect {
  fromCurrency: string
  toCurrency: string
  rate: string
  /** The day the (oldest) saved rate it comes from is for. */
  date: string
  source: RateSource
}

export const ACCOUNT_TYPES = ['cash', 'checking', 'savings', 'emergency_fund', 'credit_card', 'loan', 'investment', 'asset', 'other'] as const
export type AccountType = (typeof ACCOUNT_TYPES)[number]
export const LIABILITY_TYPES: readonly AccountType[] = ['credit_card', 'loan']
/** Kept out of the budget whatever the form says. */
export const OFF_BUDGET_TYPES: readonly AccountType[] = ['emergency_fund']

export interface Account {
  id: string
  name: string
  type: AccountType
  currency: string
  onBudget: boolean
  openingBalance: Minor
  openingDate: string
  archived: boolean
  sortOrder: number
  notes: string
}

export interface AccountInput {
  name: string
  type: AccountType
  currency: string
  onBudget: boolean
  openingBalance?: Minor
  openingDate: string
  notes?: string
  sortOrder?: number
}

export type CategoryKind = 'expense' | 'income'

export interface Category {
  id: string
  groupId: string
  name: string
  hidden: boolean
  sortOrder: number
}

export interface CategoryGroup {
  id: string
  name: string
  kind: CategoryKind
  hidden: boolean
  sortOrder: number
  categories: Category[]
}

export interface CategoryGroupInput {
  name: string
  kind: CategoryKind
  hidden?: boolean
  sortOrder?: number
}

export interface CategoryInput {
  groupId: string
  name: string
  hidden?: boolean
  sortOrder?: number
}

export interface Payee {
  id: string
  name: string
  defaultCategoryId: string | null
}

export interface PayeeInput {
  name: string
  defaultCategoryId?: string | null
}

export interface Tag {
  id: string
  name: string
  color: string | null
}

export interface TagInput {
  name: string
  color?: string | null
}

export type ClearedState = 'uncleared' | 'cleared' | 'reconciled'

export interface ForeignAmount {
  amount: Minor
  currency: string
  rate: string
}

export interface Split {
  id: string
  amount: Minor
  categoryId: string | null
  payeeId: string | null
  notes: string
}

export interface SplitInput {
  amount: Minor
  categoryId?: string | null
  payeeId?: string | null
  notes?: string
}

export interface Transaction {
  id: string
  accountId: string
  date: string
  /** Signed minor units in the account's currency: negative is money out. */
  amount: Minor
  payeeId: string | null
  categoryId: string | null
  notes: string
  cleared: ClearedState
  transferId: string | null
  transferAccountId: string | null
  scheduleId: string | null
  importBatchId: string | null
  foreign: ForeignAmount | null
  tagIds: string[]
  /** Parts of a split; empty when the transaction is not split. */
  splits: Split[]
}

export interface TransactionInput {
  accountId: string
  date: string
  amount: Minor
  payeeId?: string | null
  categoryId?: string | null
  notes?: string
  cleared?: ClearedState
  tagIds?: string[]
  /** Two or more parts that sum to `amount`, or empty for a plain transaction. */
  splits?: SplitInput[]
  foreign?: ForeignAmount | null
  scheduleId?: string | null
}

/** `amount` is positive, in the source account's currency. Between currencies give `toAmount` and/or `rate`. */
export interface TransferInput {
  fromAccountId: string
  toAccountId: string
  date: string
  amount: Minor
  toAmount?: Minor | null
  rate?: string | null
  payeeId?: string | null
  /** Only when exactly one side is on budget; stored on that side. */
  categoryId?: string | null
  notes?: string
  cleared?: ClearedState
  tagIds?: string[]
  scheduleId?: string | null
}

export interface TransactionFilter {
  accountId?: string
  categoryId?: string
  payeeId?: string
  tagId?: string
  fromDate?: string
  toDate?: string
  search?: string
  minAmount?: Minor
  maxAmount?: Minor
  cleared?: ClearedState
  importBatchId?: string
  /** 1–5000 rows; default 500. */
  limit?: number
  offset?: number
  /** Keyset paging: rows after this one in newest-first order. */
  before?: PageCursor
}

export interface PageCursor {
  date: string
  id: string
}

/** Count and totals per currency of the rows a filter matches. */
export interface TransactionSummary {
  currency: string
  count: number
  income: Minor
  /** Negative. */
  expense: Minor
  /** Net of transfer sides in the matched rows. */
  transfers: Minor
}

/** One change applied to many transactions. Unset fields are left alone. */
export interface BulkUpdate {
  ids: string[]
  /** Plain transactions only; splits and transfers are skipped. */
  categoryId?: string | null
  clearCategory?: boolean
  payeeId?: string | null
  clearPayee?: boolean
  cleared?: ClearedState | null
  addTagIds?: string[]
  removeTagIds?: string[]
}

export interface BulkResult {
  changed: number
  skipped: number
}

export interface ReconcileInput {
  accountId: string
  statementDate: string
  statementBalance: Minor
}

export interface ReconcileResult {
  reconciled: number
  clearedBalance: Minor
}

export interface PayeeMergeInput {
  targetId: string
  sourceIds: string[]
}

export interface BudgetEntry {
  month: string
  categoryId: string
  /** Minor units of the base currency. */
  assigned: Minor
  rollover: boolean
}

/** One expense category in the budget month (`src-tauri/src/services/budget.rs`). */
export interface BudgetLine {
  categoryId: string
  carried: Minor
  assigned: Minor
  activity: Minor
  available: Minor
  rollover: boolean
  /** Whether the category has money this month (assigned or carried in); never overspent when not. */
  budgeted: boolean
}

/** One month of the optional overall monthly budget (D27), in the base currency. */
export interface MonthlyBudgetMonth {
  month: string
  /** The monthly amount in force that month. */
  amount: Minor
  /** What was left the month before; never negative (an overspend is not carried). */
  carried: Minor
  /** amount + carried */
  available: Minor
  /** Spending in expense categories (a refund lowers it). */
  spent: Minor
  /** available − spent; negative when the month went over. */
  left: Minor
}

/** The overall monthly budget over several months, for the chart. */
export interface MonthlyBudgetHistory {
  currency: string
  decimals: number
  /** The amount in force in the last month asked for; null when the monthly budget is off. */
  amount: Minor | null
  /** Every month asked for in which the monthly budget was on, oldest first. */
  months: MonthlyBudgetMonth[]
  missingRates: number
  missingCurrencies: string[]
}

export interface IncomeLine {
  /** null: starting balances of budget accounts opened that month. */
  categoryId: string | null
  amount: Minor
}

/** The budget screen for one month, every amount in the base currency. */
export interface BudgetView {
  currency: string
  decimals: number
  month: string
  carriedToBudget: Minor
  income: Minor
  assigned: Minor
  activity: Minor
  available: Minor
  toBudget: Minor
  overspent: number
  lines: BudgetLine[]
  /** The overall monthly budget for this month; null when none is on. */
  monthly: MonthlyBudgetMonth | null
  incomeLines: IncomeLine[]
  uncategorizedCount: number
  uncategorizedAmount: Minor
  missingRates: number
  missingCurrencies: string[]
}

export interface ReportInput {
  from: string
  to: string
}

export interface MonthFlow {
  month: string
  income: Minor
  /** Money out, negative. */
  expense: Minor
  net: Minor
}

export interface CategoryAmount {
  /** null: money out with no category. */
  categoryId: string | null
  /** Spent (refunds taken off). */
  amount: Minor
}

export interface TrendPoint {
  month: string
  categoryId: string | null
  amount: Minor
}

export interface NetWorthPoint {
  date: string
  assets: Minor
  liabilities: Minor
  net: Minor
}

/** Reports for a date range, in the base currency (`src-tauri/src/database/repo/reports.rs`). */
export interface Report {
  currency: string
  decimals: number
  from: string
  to: string
  income: Minor
  expense: Minor
  months: MonthFlow[]
  spending: CategoryAmount[]
  trends: TrendPoint[]
  netWorth: NetWorthPoint[]
  missingRates: number
  missingCurrencies: string[]
}

export interface InsightsInput {
  from: string
  to: string
  /** Only these accounts; empty or missing for every account. */
  accountIds?: string[]
}

export interface DayFlow {
  date: string
  income: Minor
  /** Spent: positive (refunds taken off). */
  spent: Minor
}

export interface NamedAmount {
  /** null: spending with no payee. */
  id: string | null
  name: string
  amount: Minor
}

export interface AccountSeries {
  accountId: string
  /** Balance at each month end in `Insights.months`, in the base currency. */
  balances: Minor[]
}

/** The Visualizations page's data (`src-tauri/src/database/repo/insights.rs`). */
export interface Insights {
  currency: string
  decimals: number
  from: string
  to: string
  days: DayFlow[]
  spending: CategoryAmount[]
  /** Income by category; null is money in with no category. */
  income: CategoryAmount[]
  payees: NamedAmount[]
  tags: NamedAmount[]
  months: string[]
  accounts: AccountSeries[]
  missingRates: number
  missingCurrencies: string[]
}

export type TextOp = 'is' | 'contains' | 'startsWith' | 'endsWith'
export type AmountOp = 'eq' | 'lt' | 'lte' | 'gt' | 'gte'
export type AmountDirection = 'expense' | 'income'

export type RuleCondition =
  | { field: 'payee'; op: TextOp; value: string }
  | { field: 'notes'; op: TextOp; value: string }
  /** With a direction, `value` (zero or more) is compared with the size of the amount; without one, with the signed amount. */
  | { field: 'amount'; op: AmountOp; value: Minor; direction?: AmountDirection }
  | { field: 'account'; accountId: string }

export type RuleAction =
  | { action: 'setCategory'; categoryId: string }
  | { action: 'setPayee'; payeeId: string }
  | { action: 'addTags'; tagIds: string[] }

export type MatchMode = 'all' | 'any'

export interface Rule {
  id: string
  name: string
  position: number
  enabled: boolean
  matchMode: MatchMode
  conditions: RuleCondition[]
  actions: RuleAction[]
}

export interface RuleInput {
  name: string
  enabled?: boolean
  matchMode?: MatchMode
  conditions: RuleCondition[]
  actions: RuleAction[]
}

export type FrequencyUnit = 'day' | 'week' | 'month' | 'year'

export interface Frequency {
  unit: FrequencyUnit
  interval: number
  /** 1–31, or -1 for the last day; monthly and yearly schedules only. */
  monthDay?: number
  /** Move a date on a weekend to the Friday before or the Monday after (not for daily schedules). */
  weekend?: WeekendShift
}

export type WeekendShift = 'before' | 'after'

export interface Schedule {
  id: string
  name: string
  accountId: string
  transferAccountId: string | null
  amount: Minor
  payeeId: string | null
  categoryId: string | null
  notes: string
  frequency: Frequency
  startDate: string
  endDate: string | null
  nextDate: string | null
  autoPost: boolean
  active: boolean
}

export interface ScheduleInput {
  name: string
  accountId: string
  transferAccountId?: string | null
  amount: Minor
  payeeId?: string | null
  categoryId?: string | null
  notes?: string
  frequency: Frequency
  startDate: string
  endDate?: string | null
  nextDate?: string | null
  autoPost?: boolean
  active?: boolean
}

/** Rules only fill empty fields (`fillEmpty`, the default) or replace what is there. */
export type RuleMode = 'fillEmpty' | 'overwrite'

/** One past transaction a rule would change. */
export interface RuleChange {
  transactionId: string
  accountId: string
  date: string
  amount: Minor
  payeeId: string | null
  categoryId: string | null
  newPayeeId: string | null
  newCategoryId: string | null
  addedTagIds: string[]
}

export interface RulePreview {
  /** Past transactions the conditions match. */
  matched: number
  /** Of those, the ones the rule would change. */
  changed: number
  skippedReconciled: number
  /** Transfers and split transactions, which rules leave alone. */
  skippedOther: number
  /** Matches where an earlier rule takes the same field first. Equal to `matched`: the rule never fires. */
  shadowed: number
  /** Budget months (`YYYY-MM`) the changes fall in. */
  months: string[]
  /** The first 100 changes, oldest first. */
  changes: RuleChange[]
}

export interface RuleApplyResult {
  changed: number
  /** The safety backup made first, when anything changed. */
  safetyBackup: string | null
}

/** One date of a schedule that is due, or will be. */
export interface Occurrence {
  scheduleId: string
  name: string
  accountId: string
  transferAccountId: string | null
  amount: Minor
  payeeId: string | null
  categoryId: string | null
  /** The series date; post or skip by this date. */
  date: string
  /** The day it is due: `date`, or moved off a weekend. */
  dueDate: string
  overdue: boolean
  autoPost: boolean
}

/** Changes made in the "Post now" sheet; missing fields come from the schedule. */
export interface PostEdit {
  date?: string
  /** Signed like the schedule's amount. */
  amount?: Minor
  notes?: string
}

export interface Posted {
  scheduleId: string
  name: string
  date: string
  amount: Minor
  transactionId: string
}

export interface AutoPostResult {
  posted: Posted[]
  failed: { scheduleId: string; name: string; error: string }[]
  /** Today is before the last run: the clock was set back. Nothing was posted. */
  clockBack: boolean
  /** Set (nothing posted) after a long gap, until the user confirms: how many would post. */
  needsConfirmation: number | null
  daysSinceLastRun: number | null
  /** More missed dates than one run posts; the rest post next time. */
  capped: boolean
}

export interface AccountBalance {
  accountId: string
  currency: string
  balance: Minor
  clearedBalance: Minor
  transactionCount: number
}

export interface CurrencyTotal {
  currency: string
  assets: Minor
  liabilities: Minor
  net: Minor
}

/** Every ledger operation. Implemented over IPC (Tauri) and over localStorage (browser preview). */
export interface LedgerBackend {
  readonly kind: 'tauri' | 'preview'

  metaInfo(): Promise<MetaInfo>

  currencyList(): Promise<Currency[]>
  currencySetEnabled(code: string, enabled: boolean): Promise<Currency>
  currencySetBase(code: string): Promise<Currency>
  rateList(fromCurrency?: string): Promise<ExchangeRate[]>
  rateSet(input: ExchangeRateInput): Promise<ExchangeRate>
  rateDelete(id: string): Promise<void>
  rateFind(fromCurrency: string, toCurrency: string, date: string): Promise<ExchangeRate | null>
  /** Saved for the pair, else inverted, else worked out through the base currency. */
  rateInEffect(fromCurrency: string, toCurrency: string, date: string): Promise<RateInEffect | null>

  accountList(includeArchived?: boolean): Promise<Account[]>
  accountCreate(input: AccountInput): Promise<Account>
  accountUpdate(id: string, input: AccountInput): Promise<Account>
  accountSetArchived(id: string, archived: boolean): Promise<Account>
  accountDelete(id: string): Promise<void>

  categoryTree(): Promise<CategoryGroup[]>
  categoryGroupCreate(input: CategoryGroupInput): Promise<CategoryGroup>
  categoryGroupUpdate(id: string, input: CategoryGroupInput): Promise<CategoryGroup>
  categoryGroupDelete(id: string): Promise<void>
  categoryCreate(input: CategoryInput): Promise<Category>
  categoryUpdate(id: string, input: CategoryInput): Promise<Category>
  categoryDelete(id: string): Promise<void>

  payeeList(): Promise<Payee[]>
  payeeCreate(input: PayeeInput): Promise<Payee>
  payeeUpdate(id: string, input: PayeeInput): Promise<Payee>
  payeeDelete(id: string): Promise<void>
  payeeMerge(input: PayeeMergeInput): Promise<Payee>
  /** The payee's default category, else the one most used on its recent transactions. */
  payeeUsualCategory(id: string): Promise<string | null>

  tagList(): Promise<Tag[]>
  tagCreate(input: TagInput): Promise<Tag>
  tagUpdate(id: string, input: TagInput): Promise<Tag>
  tagDelete(id: string): Promise<void>

  transactionList(filter?: TransactionFilter): Promise<Transaction[]>
  transactionGet(id: string): Promise<Transaction>
  transactionCreate(input: TransactionInput): Promise<Transaction>
  transactionUpdate(id: string, input: TransactionInput): Promise<Transaction>
  transactionDelete(id: string): Promise<void>
  transferCreate(input: TransferInput): Promise<[Transaction, Transaction]>
  transferUpdate(transferId: string, input: TransferInput): Promise<[Transaction, Transaction]>
  transactionSummary(filter?: TransactionFilter): Promise<TransactionSummary[]>
  transactionBulkUpdate(change: BulkUpdate): Promise<BulkResult>
  transactionBulkDelete(ids: string[]): Promise<BulkResult>
  accountReconcile(input: ReconcileInput): Promise<ReconcileResult>

  balanceAccounts(asOf?: string): Promise<AccountBalance[]>
  balanceTotals(asOf?: string): Promise<CurrencyTotal[]>

  budgetMonth(month: string): Promise<BudgetEntry[]>
  budgetSet(entry: BudgetEntry): Promise<BudgetEntry>
  budgetView(month: string): Promise<BudgetView>
  /** Copy last month's assigned amounts into categories with nothing assigned; returns how many. */
  budgetCopyLastMonth(month: string): Promise<number>
  /** Set the overall monthly budget from `month` on; null (or 0) turns it off from then. */
  budgetMonthlySet(month: string, amount: Minor | null): Promise<void>
  /** The overall monthly budget for the `months` months ending with `to`. */
  budgetMonthlyHistory(to: string, months: number): Promise<MonthlyBudgetHistory>
  reportRun(input: ReportInput): Promise<Report>
  insightsRun(input: InsightsInput): Promise<Insights>

  ruleList(): Promise<Rule[]>
  ruleCreate(input: RuleInput): Promise<Rule>
  ruleUpdate(id: string, input: RuleInput): Promise<Rule>
  ruleDelete(id: string): Promise<void>
  ruleReorder(ids: string[]): Promise<Rule[]>

  scheduleList(): Promise<Schedule[]>
  scheduleCreate(input: ScheduleInput): Promise<Schedule>
  scheduleUpdate(id: string, input: ScheduleInput): Promise<Schedule>
  scheduleDelete(id: string): Promise<void>

  /** What a rule (as edited) would change in past transactions from `fromDate`. */
  rulePreview(ruleId: string | null, input: RuleInput, fromDate: string | null, mode: RuleMode): Promise<RulePreview>
  /** Apply a saved rule to past transactions; a safety backup is made first. */
  ruleApply(id: string, fromDate: string | null, mode: RuleMode): Promise<RuleApplyResult>
  /** Dates due from `today` (the phone's date) until `days` ahead, overdue ones included. */
  scheduleUpcoming(today: string, days: number): Promise<Occurrence[]>
  schedulePost(id: string, date: string, edit?: PostEdit): Promise<Transaction[]>
  scheduleSkip(id: string, date: string): Promise<Schedule>
  scheduleAutoPost(today: string, confirmGap?: boolean): Promise<AutoPostResult>
}
