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

export const ACCOUNT_TYPES = ['cash', 'checking', 'savings', 'credit_card', 'loan', 'investment', 'asset', 'other'] as const
export type AccountType = (typeof ACCOUNT_TYPES)[number]
export const LIABILITY_TYPES: readonly AccountType[] = ['credit_card', 'loan']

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

export type TextOp = 'is' | 'contains' | 'startsWith' | 'endsWith'
export type AmountOp = 'eq' | 'lt' | 'lte' | 'gt' | 'gte'

export type RuleCondition =
  | { field: 'payee'; op: TextOp; value: string }
  | { field: 'notes'; op: TextOp; value: string }
  | { field: 'amount'; op: AmountOp; value: Minor }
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
}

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

  ruleList(): Promise<Rule[]>
  ruleCreate(input: RuleInput): Promise<Rule>
  ruleUpdate(id: string, input: RuleInput): Promise<Rule>
  ruleDelete(id: string): Promise<void>
  ruleReorder(ids: string[]): Promise<Rule[]>

  scheduleList(): Promise<Schedule[]>
  scheduleCreate(input: ScheduleInput): Promise<Schedule>
  scheduleUpdate(id: string, input: ScheduleInput): Promise<Schedule>
  scheduleDelete(id: string): Promise<void>
}
