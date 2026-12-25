import { compute as computeBudget, monthly as monthlyBudget, nextMonth, previousMonth, type MonthInput } from '@/lib/budget'
import { convertMinor, divideRate, formatMinor, isMinor, normalizeRate } from '@/lib/money'
import { Recurrence } from '@/lib/recurrence'
import { isEmptyOutcome, ruleMatches, runRules, type Subject } from '@/lib/rules'
import type {
  Account,
  AccountBalance,
  AccountInput,
  BudgetEntry,
  BudgetView,
  BulkResult,
  BulkUpdate,
  Category,
  CategoryGroup,
  Currency,
  CurrencyTotal,
  ExchangeRate,
  Insights,
  InsightsInput,
  LedgerBackend,
  MetaInfo,
  Occurrence,
  Payee,
  Posted,
  RateInEffect,
  Report,
  ReportInput,
  Rule,
  RuleChange,
  RuleInput,
  RuleMode,
  Schedule,
  ScheduleInput,
  Split,
  Tag,
  Transaction,
  TransactionFilter,
  TransactionInput,
  TransactionSummary,
  TransferInput,
} from './types'
import { LIABILITY_TYPES, OFF_BUDGET_TYPES } from './types'

/**
 * **Preview data only.** A localStorage stand-in for the Rust ledger, so the UI can be built
 * and demonstrated in a plain browser (`vite dev`, tests). It keeps the same shapes and the main
 * rules (unique names, splits that add up, matching transfer sides), but it is not the source
 * of truth: the real app always uses SQLite through `tauriLedger`.
 */

export const PREVIEW_STORAGE_KEY = 'cuneva:preview-ledger:v1'

interface Store {
  meta: MetaInfo
  currencies: Currency[]
  rates: ExchangeRate[]
  accounts: Account[]
  groups: Omit<CategoryGroup, 'categories'>[]
  categories: Category[]
  payees: Payee[]
  tags: Tag[]
  /** Top-level rows; split parts live inside `splits`. */
  transactions: Transaction[]
  budget: BudgetEntry[]
  /** The overall monthly budget (D27): the amount set from each month on; 0 turns it off. */
  monthlyBudget?: { fromMonth: string; amount: number }[]
  rules: Rule[]
  schedules: Schedule[]
  /** The last day auto-post ran (to notice a clock set back). */
  lastAutoPost?: string
}

const CURRENCIES: [string, string, string, number][] = [
  ['INR', 'Indian Rupee', '₹', 2],
  ['USD', 'US Dollar', '$', 2],
  ['EUR', 'Euro', '€', 2],
  ['GBP', 'Pound Sterling', '£', 2],
  ['AED', 'UAE Dirham', 'د.إ', 2],
  ['SGD', 'Singapore Dollar', 'S$', 2],
  ['JPY', 'Yen', '¥', 0],
  ['KWD', 'Kuwaiti Dinar', 'KD', 3],
]

const DEFAULT_CATEGORIES: [string, 'expense' | 'income', string[]][] = [
  ['Income', 'income', ['Salary', 'Business income', 'Interest and dividends', 'Other income']],
  ['Housing', 'expense', ['Rent', 'Home maintenance', 'Electricity', 'Water', 'Cooking gas']],
  ['Food', 'expense', ['Groceries', 'Dining out', 'Food delivery']],
  ['Transport', 'expense', ['Fuel', 'Public transport', 'Cabs and autos', 'Vehicle maintenance']],
  ['Bills', 'expense', ['Mobile and internet', 'Subscriptions', 'Insurance', 'Bank charges']],
  ['Health', 'expense', ['Doctor and hospital', 'Medicines', 'Fitness']],
  ['Shopping', 'expense', ['Clothing', 'Electronics', 'Household items']],
  ['Lifestyle', 'expense', ['Entertainment', 'Travel', 'Hobbies']],
  ['Education', 'expense', ['School and college fees', 'Books and courses']],
  ['Personal', 'expense', ['Personal care', 'Gifts and donations']],
  ['Taxes', 'expense', ['Income tax', 'Other taxes']],
]

function newId(): string {
  return crypto.randomUUID()
}

function fail(message: string): never {
  throw new Error(message)
}

function seed(): Store {
  const groups: Store['groups'] = []
  const categories: Category[] = []
  DEFAULT_CATEGORIES.forEach(([name, kind, names], groupOrder) => {
    const groupId = newId()
    groups.push({ id: groupId, name, kind, hidden: false, sortOrder: groupOrder })
    names.forEach((n, order) => categories.push({ id: newId(), groupId, name: n, hidden: false, sortOrder: order }))
  })
  return {
    meta: { dbId: newId(), schemaVersion: 1, createdAt: new Date().toISOString(), createdOnPlatform: 'web' },
    currencies: CURRENCIES.map(([code, name, symbol, decimals]) => ({ code, name, symbol, decimals, enabled: code === 'INR', isBase: code === 'INR' })),
    rates: [],
    accounts: [],
    groups,
    categories,
    payees: [],
    tags: [],
    transactions: [],
    budget: [],
    rules: [],
    schedules: [],
  }
}

function load(): Store {
  const raw = localStorage.getItem(PREVIEW_STORAGE_KEY)
  if (raw) {
    try {
      return JSON.parse(raw) as Store
    } catch {
      // fall through to a fresh seed
    }
  }
  const store = seed()
  save(store)
  return store
}

function save(store: Store): void {
  localStorage.setItem(PREVIEW_STORAGE_KEY, JSON.stringify(store))
}

/** Run a change on a copy and save it only if nothing threw (all or nothing, like a transaction). */
async function mutate<T>(fn: (store: Store) => T): Promise<T> {
  const store = load()
  const result = fn(store)
  save(store)
  return structuredClone(result)
}

async function read<T>(fn: (store: Store) => T): Promise<T> {
  return structuredClone(fn(load()))
}

const DATE = /^\d{4}-\d{2}-\d{2}$/

function checkDate(date: string, what: string): void {
  const d = new Date(`${date}T00:00:00Z`)
  if (!DATE.test(date) || Number.isNaN(d.getTime()) || d.toISOString().slice(0, 10) !== date) fail(`${what} “${date}” is not a valid date (YYYY-MM-DD)`)
}

function checkMinor(value: number, what: string): void {
  if (!isMinor(value)) fail(`${what} must be a whole number of minor units`)
}

function cleanName(raw: string, what: string, max: number): string {
  const name = raw.trim()
  if (!name || [...name].length > max) fail(`${what} must be 1–${max} characters`)
  return name
}

function unique<T extends { id: string; name: string }>(items: T[], name: string, exceptId?: string): void {
  if (items.some((i) => i.id !== exceptId && i.name.toLowerCase() === name.toLowerCase())) fail('an item with that name already exists')
}

function find<T extends { id: string }>(items: T[], id: string, what: string): T {
  return items.find((i) => i.id === id) ?? fail(`not found: ${what} ${id}`)
}

function currency(store: Store, code: string): Currency {
  return store.currencies.find((c) => c.code === code) ?? fail(`not found: currency ${code}`)
}


function buildTransaction(store: Store, input: TransactionInput, id: string): Transaction {
  const account = find(store.accounts, input.accountId, 'account')
  checkDate(input.date, 'date')
  checkMinor(input.amount, 'amount')
  if (input.categoryId) find(store.categories, input.categoryId, 'category')
  if (input.payeeId) find(store.payees, input.payeeId, 'payee')
  for (const tagId of input.tagIds ?? []) find(store.tags, tagId, 'tag')
  const decimals = currency(store, account.currency).decimals
  if (input.foreign) {
    const foreign = currency(store, input.foreign.currency)
    if (foreign.code === account.currency) fail("a foreign amount must be in a currency other than the account's")
    if (convertMinor(input.foreign.amount, foreign.decimals, decimals, input.foreign.rate) !== input.amount) fail('the amount does not match the foreign amount at that rate')
  }
  const parts = input.splits ?? []
  let splits: Split[] = []
  if (parts.length) {
    if (parts.length < 2) fail('a split needs 2–100 parts')
    if (input.categoryId) fail('a split transaction has no category of its own; set it on each part')
    parts.forEach((p) => checkMinor(p.amount, 'amount'))
    if (parts.reduce((sum, p) => sum + p.amount, 0) !== input.amount) fail('the parts of the split do not add up to its amount')
    splits = parts.map((p) => ({ id: newId(), amount: p.amount, categoryId: p.categoryId ?? null, payeeId: p.payeeId ?? input.payeeId ?? null, notes: p.notes ?? '' }))
  }
  return {
    id,
    accountId: input.accountId,
    date: input.date,
    amount: input.amount,
    payeeId: input.payeeId ?? null,
    categoryId: input.categoryId ?? null,
    notes: input.notes ?? '',
    cleared: input.cleared ?? 'uncleared',
    transferId: null,
    transferAccountId: null,
    scheduleId: input.scheduleId ?? null,
    importBatchId: null,
    foreign: input.foreign ? { ...input.foreign, rate: normalizeRate(input.foreign.rate) } : null,
    tagIds: [...new Set(input.tagIds ?? [])].sort(),
    splits,
  }
}

function buildTransfer(store: Store, input: TransferInput, ids: [string, string], transferId: string): [Transaction, Transaction] {
  if (input.fromAccountId === input.toAccountId) fail('a transfer needs two different accounts')
  const from = find(store.accounts, input.fromAccountId, 'account')
  const to = find(store.accounts, input.toAccountId, 'account')
  checkDate(input.date, 'date')
  checkMinor(input.amount, 'amount')
  if (input.amount <= 0) fail('the transfer amount must be greater than zero')
  let toAmount = input.amount
  let foreign: Transaction['foreign'] = null
  if (from.currency !== to.currency) {
    const fromDecimals = currency(store, from.currency).decimals
    const toDecimals = currency(store, to.currency).decimals
    const computed = input.rate ? convertMinor(input.amount, fromDecimals, toDecimals, input.rate) : null
    if (input.toAmount != null && computed != null && input.toAmount !== computed) fail('the amount received does not match the rate')
    toAmount = input.toAmount ?? computed ?? fail('a transfer between currencies needs the rate or the amount received')
    if (toAmount <= 0) fail('the amount received must be greater than zero')
    if (input.rate) foreign = { amount: input.amount, currency: from.currency, rate: normalizeRate(input.rate) }
  } else if ((input.toAmount != null && input.toAmount !== input.amount) || input.rate) {
    fail('both accounts use the same currency, so the amounts must be equal and need no rate')
  }
  const category = input.categoryId ?? null
  if (category && from.onBudget === to.onBudget) fail('a transfer between two budget (or two off-budget) accounts has no category')
  const side = (id: string, accountId: string, other: string, amount: number, categoryId: string | null, f: Transaction['foreign']): Transaction => ({
    id,
    accountId,
    date: input.date,
    amount,
    payeeId: input.payeeId ?? null,
    categoryId,
    notes: input.notes ?? '',
    cleared: input.cleared ?? 'uncleared',
    transferId,
    transferAccountId: other,
    scheduleId: input.scheduleId ?? null,
    importBatchId: null,
    foreign: f,
    tagIds: [...new Set(input.tagIds ?? [])].sort(),
    splits: [],
  })
  return [
    side(ids[0], from.id, to.id, -input.amount, category && from.onBudget ? category : null, null),
    side(ids[1], to.id, from.id, toAmount, category && to.onBudget ? category : null, foreign),
  ]
}

function balances(store: Store, asOf?: string): (AccountBalance & { type: Account['type'] })[] {
  return store.accounts.map((a) => {
    const rows = store.transactions.filter((t) => t.accountId === a.id && (!asOf || t.date <= asOf))
    const sum = (list: Transaction[]) => list.reduce((s, t) => s + t.amount, 0)
    return {
      accountId: a.id,
      currency: a.currency,
      type: a.type,
      balance: a.openingBalance + sum(rows),
      clearedBalance: a.openingBalance + sum(rows.filter((t) => t.cleared !== 'uncleared')),
      transactionCount: rows.length,
    }
  })
}

function checkRule(store: Store, input: RuleInput): void {
  cleanName(input.name, 'rule name', 100)
  if (!input.conditions.length || input.conditions.length > 20) fail('a rule needs 1–20 conditions')
  if (!input.actions.length || input.actions.length > 10) fail('a rule needs 1–10 actions')
  for (const a of input.actions) {
    if (a.action === 'setCategory') find(store.categories, a.categoryId, 'category')
    if (a.action === 'setPayee') find(store.payees, a.payeeId, 'payee')
    if (a.action === 'addTags') a.tagIds.forEach((t) => find(store.tags, t, 'tag'))
  }
}

function toSchedule(input: ScheduleInput, id: string): Schedule {
  cleanName(input.name, 'schedule name', 100)
  checkDate(input.startDate, 'start date')
  if (input.endDate) checkDate(input.endDate, 'end date')
  if (input.frequency.interval < 1 || input.frequency.interval > 999) fail('repeat every 1–999 periods')
  if (!input.amount) fail('enter an amount')
  if (input.transferAccountId && input.amount > 0) fail('a scheduled transfer moves money out of its account; enter it as money out')
  if (input.frequency.weekend && input.frequency.unit === 'day') fail('a daily schedule cannot move off weekends')
  if (!new Recurrence(input.frequency, input.startDate, input.endDate ?? null).firstOnOrAfter(input.startDate)) fail('this schedule has no dates between its start and end')
  return {
    id,
    name: input.name.trim(),
    accountId: input.accountId,
    transferAccountId: input.transferAccountId ?? null,
    amount: input.amount,
    payeeId: input.payeeId ?? null,
    categoryId: input.categoryId ?? null,
    notes: input.notes ?? '',
    frequency: input.frequency,
    startDate: input.startDate,
    endDate: input.endDate ?? null,
    nextDate: new Recurrence(input.frequency, input.startDate, input.endDate ?? null).firstOnOrAfter(input.nextDate ?? input.startDate),
    autoPost: input.autoPost ?? false,
    active: input.active ?? true,
  }
}

function sortedRules(s: Store): Rule[] {
  return [...s.rules].sort((a, b) => a.position - b.position)
}

function payeeName(s: Store): (id: string) => string | undefined {
  return (id) => s.payees.find((p) => p.id === id)?.name
}

/** Rules on a transaction created by hand or by a schedule: fill empty fields, add tags. */
function fillFromRules(s: Store, input: TransactionInput): TransactionInput {
  const rules = sortedRules(s).filter((r) => r.enabled)
  if (!rules.length) return input
  const name = payeeName(s)
  const subject: Subject = {
    payeeTexts: input.payeeId && name(input.payeeId) ? [name(input.payeeId)!] : [],
    notes: input.notes ?? '',
    amount: input.amount,
    accountId: input.accountId,
  }
  const canCategorize = !input.splits?.length
  const out = runRules(rules, subject, { payeeId: input.payeeId ?? null, categoryId: input.categoryId ?? null, tagIds: input.tagIds ?? [] }, 'fillEmpty', canCategorize, name)
  const payeeId = out.payeeId ?? input.payeeId ?? null
  let categoryId = out.categoryId ?? input.categoryId ?? null
  if (!categoryId && canCategorize && out.payeeId) categoryId = s.payees.find((p) => p.id === out.payeeId)?.defaultCategoryId ?? null
  return { ...input, payeeId, categoryId, tagIds: [...(input.tagIds ?? []), ...out.tagIds] }
}

/** Past rows a rule would change (the preview copy of `rules::preview`). */
function ruleChanges(s: Store, rule: Rule, fromDate: string | null, mode: RuleMode, earlier: Rule[], limit = 100) {
  const name = payeeName(s)
  const sets = (field: 'setPayee' | 'setCategory') => rule.actions.some((a) => a.action === field)
  const result = { matched: 0, changed: 0, skippedReconciled: 0, skippedOther: 0, shadowed: 0, months: [] as string[], changes: [] as RuleChange[] }
  const months = new Set<string>()
  const rows = s.transactions.filter((t) => !fromDate || t.date >= fromDate).sort((a, b) => a.date.localeCompare(b.date) || a.id.localeCompare(b.id))
  for (const t of rows) {
    const subject: Subject = { payeeTexts: t.payeeId && name(t.payeeId) ? [name(t.payeeId)!] : [], notes: t.notes, amount: t.amount, accountId: t.accountId }
    if (!ruleMatches(rule, subject)) continue
    result.matched++
    const first = runRules(earlier, subject, { payeeId: null, categoryId: null, tagIds: [] }, 'fillEmpty', true, name)
    if ((sets('setPayee') && first.payeeId) || (sets('setCategory') && first.categoryId)) result.shadowed++
    if (t.cleared === 'reconciled') {
      result.skippedReconciled++
      continue
    }
    if (t.transferId || t.splits.length) {
      result.skippedOther++
      continue
    }
    const out = runRules([{ ...rule, enabled: true }], subject, { payeeId: t.payeeId, categoryId: t.categoryId, tagIds: t.tagIds }, mode, true, name)
    if (isEmptyOutcome(out)) continue
    result.changed++
    months.add(t.date.slice(0, 7))
    if (result.changes.length < limit)
      result.changes.push({ transactionId: t.id, accountId: t.accountId, date: t.date, amount: t.amount, payeeId: t.payeeId, categoryId: t.categoryId, newPayeeId: out.payeeId, newCategoryId: out.categoryId, addedTagIds: out.tagIds })
  }
  result.months = [...months].sort()
  return result
}

/** Write one scheduled date (plain or transfer); returns the new rows. */
function postOne(s: Store, schedule: Schedule, date: string, amount = schedule.amount, notes = schedule.notes): Transaction[] {
  if (!amount) fail('enter an amount')
  if (schedule.transferAccountId) {
    if (amount > 0) fail('a scheduled transfer moves money out of its account')
    const pair = buildTransfer(
      s,
      { fromAccountId: schedule.accountId, toAccountId: schedule.transferAccountId, date, amount: -amount, payeeId: schedule.payeeId, categoryId: schedule.categoryId, notes, cleared: 'cleared', scheduleId: schedule.id },
      [newId(), newId()],
      newId(),
    )
    s.transactions.push(...pair)
    return pair
  }
  const input = fillFromRules(s, { accountId: schedule.accountId, date, amount, payeeId: schedule.payeeId, categoryId: schedule.categoryId, notes, cleared: 'cleared', scheduleId: schedule.id })
  const t = buildTransaction(s, input, newId())
  s.transactions.push(t)
  return [t]
}

function takeNext(s: Store, id: string, date: string): [Schedule, Recurrence] {
  const schedule = find(s.schedules, id, 'schedule')
  if (!schedule.active) fail('this schedule is paused; turn it on first')
  if (schedule.nextDate !== date) fail(`${date} of “${schedule.name}” was already posted or skipped`)
  return [schedule, new Recurrence(schedule.frequency, schedule.startDate, schedule.endDate)]
}

/** Newest first by (date, id), comparing code units like SQLite, so keyset paging lines up. */
/** Top-level rows matching every filter field except paging. */
function matching(s: Store, filter: TransactionFilter): Transaction[] {
  const search = filter.search?.trim().toLowerCase()
  const payeeName = (id: string | null) => (id ? (s.payees.find((p) => p.id === id)?.name.toLowerCase() ?? '') : '')
  return s.transactions.filter(
    (t) =>
      (!filter.accountId || t.accountId === filter.accountId) &&
      (!filter.categoryId || t.categoryId === filter.categoryId || t.splits.some((p) => p.categoryId === filter.categoryId)) &&
      (!filter.payeeId || t.payeeId === filter.payeeId) &&
      (!filter.tagId || t.tagIds.includes(filter.tagId)) &&
      (!filter.fromDate || t.date >= filter.fromDate) &&
      (!filter.toDate || t.date <= filter.toDate) &&
      (filter.minAmount == null || t.amount >= filter.minAmount) &&
      (filter.maxAmount == null || t.amount <= filter.maxAmount) &&
      (!filter.cleared || t.cleared === filter.cleared) &&
      (!filter.importBatchId || t.importBatchId === filter.importBatchId) &&
      (!search || t.notes.toLowerCase().includes(search) || payeeName(t.payeeId).includes(search)),
  )
}

function checkBulk(ids: string[]): void {
  if (!ids.length || ids.length > 5000) fail('choose 1–5000 transactions')
}

function sortTransactions(list: Transaction[]): Transaction[] {
  const desc = (a: string, b: string) => (a < b ? 1 : a > b ? -1 : 0)
  return list.sort((a, b) => desc(a.date, b.date) || desc(a.id, b.id))
}


// ------------------------------------------------------------------- Phase 7: currencies, budget, reports

/** Mirrors `currencies::rate_in_effect`: saved for the pair, else inverted, else through the base. */
function rateInEffect(s: Store, from: string, to: string, date: string): RateInEffect | null {
  checkDate(date, 'date')
  currency(s, from)
  currency(s, to)
  if (from === to) fail('a rate needs two different currencies')
  const latest = (f: string, t: string) => s.rates.filter((r) => r.fromCurrency === f && r.toCurrency === t && r.date <= date).sort((a, b) => b.date.localeCompare(a.date))[0]
  const direct = latest(from, to)
  if (direct) return { fromCurrency: from, toCurrency: to, rate: direct.rate, date: direct.date, source: 'direct' }
  const inverse = latest(to, from)
  if (inverse) return { fromCurrency: from, toCurrency: to, rate: divideRate('1', inverse.rate), date: inverse.date, source: 'inverse' }
  const base = s.currencies.find((c) => c.isBase)?.code ?? 'INR'
  if (from === base || to === base) return null
  const a = latest(from, base)
  const b = latest(to, base)
  if (!a || !b) return null
  return { fromCurrency: from, toCurrency: to, rate: divideRate(a.rate, b.rate), date: a.date < b.date ? a.date : b.date, source: 'cross' }
}

interface Missing {
  count: number
  currencies: Set<string>
}

/** `amount` in the base currency on `date` (the rate saved on or before it), or null (D23). */
function toBase(s: Store, amount: number, code: string, date: string, missing?: Missing, rows = 1): number | null {
  const base = s.currencies.find((c) => c.isBase)?.code ?? 'INR'
  if (code === base) return amount
  const rate = s.rates.filter((r) => r.fromCurrency === code && r.toCurrency === base && r.date <= date).sort((a, b) => b.date.localeCompare(a.date))[0]
  if (!rate) {
    if (missing && amount !== 0) {
      missing.count += rows
      missing.currencies.add(code)
    }
    return null
  }
  return convertMinor(amount, currency(s, code).decimals, currency(s, base).decimals, rate.rate)
}

interface Leaf {
  date: string
  accountId: string
  categoryId: string | null
  amount: number
  transferId: string | null
}

/** Split parts in place of their parent, as the SQL reads `is_parent = 0`. */
function leaves(s: Store): Leaf[] {
  return s.transactions.flatMap((t) =>
    t.splits.length
      ? t.splits.map((p) => ({ date: t.date, accountId: t.accountId, categoryId: p.categoryId, amount: p.amount, transferId: null }))
      : [{ date: t.date, accountId: t.accountId, categoryId: t.categoryId, amount: t.amount, transferId: t.transferId }],
  )
}

function kindOf(s: Store): (categoryId: string | null) => CategoryGroup['kind'] | null {
  const groups = new Map(s.groups.map((g) => [g.id, g.kind]))
  const cats = new Map(s.categories.map((c) => [c.id, groups.get(c.groupId) ?? null]))
  return (id) => (id ? (cats.get(id) ?? null) : null)
}

/** Every month up to `month` as the budget maths needs it (mirrors `repo::budget::ledger_months`). */
function ledgerMonths(s: Store, month: string, missing: Missing, incomeLines: Map<string | null, number>): Record<string, MonthInput> {
  const end = `${month}-31`
  const kind = kindOf(s)
  const accounts = new Map(s.accounts.map((a) => [a.id, a]))
  const months: Record<string, MonthInput> = {}
  const slot = (m: string) => (months[m] ??= { income: 0, assigned: {}, rollover: {}, activity: {} })
  for (const b of s.budget) {
    if (b.month > month) continue
    slot(b.month).assigned![b.categoryId] = b.assigned
    slot(b.month).rollover![b.categoryId] = b.rollover
  }
  for (const leaf of leaves(s)) {
    const account = accounts.get(leaf.accountId)
    const k = kind(leaf.categoryId)
    if (!account?.onBudget || !k || leaf.date > end) continue
    const amount = toBase(s, leaf.amount, account.currency, leaf.date, missing)
    if (amount === null) continue
    const m = slot(leaf.date.slice(0, 7))
    if (k === 'income') {
      m.income! += amount
      if (leaf.date.startsWith(month)) incomeLines.set(leaf.categoryId, (incomeLines.get(leaf.categoryId) ?? 0) + amount)
    } else m.activity![leaf.categoryId!] = (m.activity![leaf.categoryId!] ?? 0) + amount
  }
  for (const a of s.accounts) {
    if (!a.onBudget || !a.openingBalance || a.openingDate > end) continue
    const amount = toBase(s, a.openingBalance, a.currency, a.openingDate, missing)
    if (amount === null) continue
    slot(a.openingDate.slice(0, 7)).income! += amount
    if (a.openingDate.startsWith(month)) incomeLines.set(null, (incomeLines.get(null) ?? 0) + amount)
  }
  return months
}

/** What was spent in each month: expense activity, a refund lowering it. */
function spentByMonth(months: Record<string, MonthInput>): Record<string, number> {
  return Object.fromEntries(Object.entries(months).map(([m, input]) => [m, -Object.values(input.activity ?? {}).reduce((a, b) => a + b, 0)]))
}

function monthlyAmounts(s: Store, month: string): Record<string, number> {
  return Object.fromEntries((s.monthlyBudget ?? []).filter((b) => b.fromMonth <= month).map((b) => [b.fromMonth, b.amount]))
}

function budgetView(s: Store, month: string): BudgetView {
  if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(month)) fail(`month “${month}” is not valid (YYYY-MM)`)
  const base = s.currencies.find((c) => c.isBase) ?? fail('no base currency')
  const missing: Missing = { count: 0, currencies: new Set() }
  const kind = kindOf(s)
  const accounts = new Map(s.accounts.map((a) => [a.id, a]))
  const incomeLines = new Map<string | null, number>()
  const months = ledgerMonths(s, month, missing, incomeLines)
  let uncategorizedCount = 0
  let uncategorizedAmount = 0
  for (const leaf of leaves(s)) {
    const account = accounts.get(leaf.accountId)
    if (!account?.onBudget || leaf.categoryId || !leaf.date.startsWith(month)) continue
    if (leaf.transferId) {
      const other = s.transactions.find((t) => t.transferId === leaf.transferId && t.accountId !== leaf.accountId)
      if (!other || accounts.get(other.accountId)?.onBudget) continue
    }
    uncategorizedCount++
    uncategorizedAmount += toBase(s, leaf.amount, account.currency, leaf.date, missing) ?? 0
  }
  const expense = s.categories.filter((c) => kind(c.id) === 'expense').map((c) => c.id)
  const budget = computeBudget(expense, months, month)
  return {
    currency: base.code,
    decimals: base.decimals,
    ...budget,
    monthly: monthlyBudget(monthlyAmounts(s, month), spentByMonth(months), month, month).pop() ?? null,
    incomeLines: [...incomeLines].map(([categoryId, amount]) => ({ categoryId, amount })).sort((a, b) => (a.categoryId ?? '').localeCompare(b.categoryId ?? '')),
    uncategorizedCount,
    uncategorizedAmount,
    missingRates: missing.count,
    missingCurrencies: [...missing.currencies].sort(),
  }
}

function monthEnd(month: string): string {
  const [y, m] = month.split('-').map(Number) as [number, number]
  return `${month}-${String(new Date(Date.UTC(y, m, 0)).getUTCDate()).padStart(2, '0')}`
}

function report(s: Store, input: ReportInput): Report {
  checkDate(input.from, 'start date')
  checkDate(input.to, 'end date')
  if (input.from > input.to) fail('the start date is after the end date')
  const base = s.currencies.find((c) => c.isBase) ?? fail('no base currency')
  const monthList: string[] = []
  for (let m = input.from.slice(0, 7); m <= input.to.slice(0, 7); m = nextMonth(m)) monthList.push(m)
  if (monthList.length > 240) fail('choose at most 20 years')
  const missing: Missing = { count: 0, currencies: new Set() }
  const netMissing: Missing = { count: 0, currencies: new Set() }
  const accounts = new Map(s.accounts.map((a) => [a.id, a]))
  const kind = kindOf(s)
  const flows = new Map(monthList.map((m) => [m, { income: 0, expense: 0 }]))
  const inRange = (date: string) => date >= input.from && date <= input.to
  for (const t of s.transactions) {
    if (t.transferId || !inRange(t.date)) continue
    const value = toBase(s, t.amount, accounts.get(t.accountId)!.currency, t.date, missing)
    if (value === null) continue
    const f = flows.get(t.date.slice(0, 7))!
    if (value > 0) f.income += value
    else f.expense += value
  }
  const byCategory = new Map<string | null, number>()
  const trends = new Map<string, number>()
  for (const leaf of leaves(s)) {
    if (!inRange(leaf.date)) continue
    const isSpending = kind(leaf.categoryId) === 'expense' || (!leaf.categoryId && !leaf.transferId && leaf.amount < 0)
    if (!isSpending) continue
    const value = toBase(s, leaf.amount, accounts.get(leaf.accountId)!.currency, leaf.date)
    if (value === null) continue
    byCategory.set(leaf.categoryId, (byCategory.get(leaf.categoryId) ?? 0) - value)
    const key = `${leaf.date.slice(0, 7)}|${leaf.categoryId ?? ''}`
    trends.set(key, (trends.get(key) ?? 0) - value)
  }
  const netWorth = monthList.map((m, i) => {
    const date = i === monthList.length - 1 ? input.to : monthEnd(m)
    let assets = 0
    let liabilities = 0
    for (const b of balances(s, date)) {
      const value = toBase(s, b.balance, b.currency, date, netMissing)
      if (value === null) continue
      if (LIABILITY_TYPES.includes(b.type)) liabilities += value
      else assets += value
    }
    return { date, assets, liabilities, net: assets + liabilities }
  })
  const months = monthList.map((month) => {
    const f = flows.get(month)!
    return { month, income: f.income, expense: f.expense, net: f.income + f.expense }
  })
  return {
    currency: base.code,
    decimals: base.decimals,
    from: input.from,
    to: input.to,
    income: months.reduce((sum, m) => sum + m.income, 0),
    expense: months.reduce((sum, m) => sum + m.expense, 0),
    months,
    spending: [...byCategory].map(([categoryId, amount]) => ({ categoryId, amount })).sort((a, b) => b.amount - a.amount),
    trends: [...trends]
      .map(([key, amount]) => {
        const [month = '', id = ''] = key.split('|')
        return { month, categoryId: id || null, amount }
      })
      .sort((a, b) => a.month.localeCompare(b.month) || (a.categoryId ?? '').localeCompare(b.categoryId ?? '')),
    netWorth,
    missingRates: missing.count,
    missingCurrencies: [...new Set([...missing.currencies, ...netMissing.currencies])].sort(),
  }
}

function insights(s: Store, input: InsightsInput): Insights {
  checkDate(input.from, 'start date')
  checkDate(input.to, 'end date')
  if (input.from > input.to) fail('the start date is after the end date')
  const base = s.currencies.find((c) => c.isBase) ?? fail('no base currency')
  const monthList: string[] = []
  for (let m = input.from.slice(0, 7); m <= input.to.slice(0, 7); m = nextMonth(m)) monthList.push(m)
  if (monthList.length > 240) fail('choose at most 20 years')
  if ((input.accountIds?.length ?? 0) > 500) fail('choose at most 500 accounts')
  const only = input.accountIds?.length ? new Set(input.accountIds) : null
  const wanted = (id: string) => !only || only.has(id)
  const missing: Missing = { count: 0, currencies: new Set() }
  const netMissing: Missing = { count: 0, currencies: new Set() }
  const accounts = new Map(s.accounts.map((a) => [a.id, a]))
  const payeeNames = new Map(s.payees.map((p) => [p.id, p.name]))
  const tagNames = new Map(s.tags.map((t) => [t.id, t.name]))
  const kind = kindOf(s)
  const days = new Map<string, { income: number; spent: number }>()
  const spending = new Map<string | null, number>()
  const income = new Map<string | null, number>()
  const payees = new Map<string | null, number>()
  const tags = new Map<string, number>()
  const bump = <K>(map: Map<K, number>, key: K, value: number) => map.set(key, (map.get(key) ?? 0) + value)
  for (const t of s.transactions) {
    if (t.date < input.from || t.date > input.to || !wanted(t.accountId)) continue
    const parts = t.splits.length
      ? t.splits.map((p) => ({ categoryId: p.categoryId, payeeId: p.payeeId ?? t.payeeId, amount: p.amount, transferId: null }))
      : [{ categoryId: t.categoryId, payeeId: t.payeeId, amount: t.amount, transferId: t.transferId }]
    for (const p of parts) {
      const k = kind(p.categoryId)
      if (p.amount === 0 || (!k && (p.categoryId || p.transferId))) continue
      const value = toBase(s, p.amount, accounts.get(t.accountId)!.currency, t.date, missing)
      if (value === null) continue
      const day = days.get(t.date) ?? { income: 0, spent: 0 }
      days.set(t.date, day)
      if (k === 'income' || (!k && p.amount > 0)) {
        day.income += value
        bump(income, p.categoryId, value)
        continue
      }
      day.spent -= value
      bump(spending, p.categoryId, -value)
      bump(payees, p.payeeId, -value)
      for (const tag of new Set(t.tagIds)) bump(tags, tag, -value)
    }
  }
  const sorted = (map: Map<string | null, number>) => [...map].map(([categoryId, amount]) => ({ categoryId, amount })).sort((a, b) => b.amount - a.amount)
  const named = (list: { id: string | null; name: string; amount: number }[]) => list.sort((a, b) => b.amount - a.amount || a.name.localeCompare(b.name))
  const kept = s.accounts.filter((a) => wanted(a.id))
  const series = kept.map((a) => ({ accountId: a.id, balances: [] as number[] }))
  monthList.forEach((m, i) => {
    const date = i === monthList.length - 1 ? input.to : monthEnd(m)
    const all = new Map(balances(s, date).map((b) => [b.accountId, b]))
    kept.forEach((a, n) => {
      const b = all.get(a.id)!
      series[n]!.balances.push(toBase(s, b.balance, b.currency, date, netMissing) ?? 0)
    })
  })
  return {
    currency: base.code,
    decimals: base.decimals,
    from: input.from,
    to: input.to,
    days: [...days].sort(([a], [b]) => a.localeCompare(b)).map(([date, d]) => ({ date, ...d })),
    spending: sorted(spending),
    income: sorted(income),
    payees: named([...payees].map(([id, amount]) => ({ id, name: id ? (payeeNames.get(id) ?? '') : '', amount }))),
    tags: named([...tags].map(([id, amount]) => ({ id, name: tagNames.get(id) ?? '', amount }))),
    months: monthList,
    accounts: series,
    missingRates: missing.count,
    missingCurrencies: [...new Set([...missing.currencies, ...netMissing.currencies])].sort(),
  }
}

export const previewLedger: LedgerBackend = {
  kind: 'preview',

  metaInfo: () => read((s) => s.meta),

  currencyList: () => read((s) => [...s.currencies].sort((a, b) => Number(b.isBase) - Number(a.isBase) || Number(b.enabled) - Number(a.enabled) || a.code.localeCompare(b.code))),
  currencySetEnabled: (code, enabled) =>
    mutate((s) => {
      const c = currency(s, code)
      if (!enabled && c.isBase) fail('the base currency cannot be disabled')
      c.enabled = enabled
      return c
    }),
  currencySetBase: (code) =>
    mutate((s) => {
      const c = currency(s, code)
      s.currencies.forEach((x) => (x.isBase = false))
      Object.assign(c, { isBase: true, enabled: true })
      return c
    }),
  rateList: (fromCurrency) => read((s) => s.rates.filter((r) => !fromCurrency || r.fromCurrency === fromCurrency).sort((a, b) => b.date.localeCompare(a.date))),
  rateSet: (input) =>
    mutate((s) => {
      checkDate(input.date, 'rate date')
      const from = currency(s, input.fromCurrency)
      const to = input.toCurrency ? currency(s, input.toCurrency) : (s.currencies.find((c) => c.isBase) ?? fail('no base currency'))
      if (from.code === to.code) fail('a rate needs two different currencies')
      const rate = normalizeRate(input.rate)
      const existing = s.rates.find((r) => r.fromCurrency === from.code && r.toCurrency === to.code && r.date === input.date)
      if (existing) {
        existing.rate = rate
        return existing
      }
      const created = { id: newId(), fromCurrency: from.code, toCurrency: to.code, date: input.date, rate }
      s.rates.push(created)
      return created
    }),
  rateDelete: (id) =>
    mutate((s) => {
      find(s.rates, id, 'rate')
      s.rates = s.rates.filter((r) => r.id !== id)
    }),
  rateFind: (fromCurrency, toCurrency, date) =>
    read((s) => s.rates.filter((r) => r.fromCurrency === fromCurrency && r.toCurrency === toCurrency && r.date <= date).sort((a, b) => b.date.localeCompare(a.date))[0] ?? null),
  rateInEffect: (fromCurrency, toCurrency, date) => read((s) => rateInEffect(s, fromCurrency, toCurrency, date)),

  accountList: (includeArchived = false) => read((s) => s.accounts.filter((a) => includeArchived || !a.archived)),
  accountCreate: (input) =>
    mutate((s) => {
      const account = toAccount(s, input, newId())
      s.accounts.push(account)
      return account
    }),
  accountUpdate: (id, input) =>
    mutate((s) => {
      const old = find(s.accounts, id, 'account')
      const next = { ...toAccount(s, input, id), archived: old.archived }
      if (next.currency !== old.currency && s.transactions.some((t) => t.accountId === id)) fail('an account with transactions cannot change currency')
      Object.assign(old, next)
      return old
    }),
  accountSetArchived: (id, archived) =>
    mutate((s) => {
      const a = find(s.accounts, id, 'account')
      a.archived = archived
      return a
    }),
  accountDelete: (id) =>
    mutate((s) => {
      find(s.accounts, id, 'account')
      if (s.transactions.some((t) => t.accountId === id)) fail('the account has transactions; archive it instead')
      s.accounts = s.accounts.filter((a) => a.id !== id)
    }),

  categoryTree: () =>
    read((s) =>
      [...s.groups]
        .sort((a, b) => b.kind.localeCompare(a.kind) || a.sortOrder - b.sortOrder)
        .map((g) => ({ ...g, categories: s.categories.filter((c) => c.groupId === g.id).sort((a, b) => a.sortOrder - b.sortOrder) })),
    ),
  categoryGroupCreate: (input) =>
    mutate((s) => {
      const name = cleanName(input.name, 'group name', 100)
      unique(s.groups, name)
      const group = { id: newId(), name, kind: input.kind, hidden: input.hidden ?? false, sortOrder: input.sortOrder ?? 0 }
      s.groups.push(group)
      return { ...group, categories: [] }
    }),
  categoryGroupUpdate: (id, input) =>
    mutate((s) => {
      const group = find(s.groups, id, 'category group')
      const name = cleanName(input.name, 'group name', 100)
      unique(s.groups, name, id)
      Object.assign(group, { name, kind: input.kind, hidden: input.hidden ?? false, sortOrder: input.sortOrder ?? 0 })
      return { ...group, categories: s.categories.filter((c) => c.groupId === id) }
    }),
  categoryGroupDelete: (id) =>
    mutate((s) => {
      find(s.groups, id, 'category group')
      if (s.categories.some((c) => c.groupId === id)) fail('the group still has categories; move or delete them first')
      s.groups = s.groups.filter((g) => g.id !== id)
    }),
  categoryCreate: (input) =>
    mutate((s) => {
      find(s.groups, input.groupId, 'category group')
      const name = cleanName(input.name, 'category name', 100)
      unique(s.categories.filter((c) => c.groupId === input.groupId), name)
      const category = { id: newId(), groupId: input.groupId, name, hidden: input.hidden ?? false, sortOrder: input.sortOrder ?? 0 }
      s.categories.push(category)
      return category
    }),
  categoryUpdate: (id, input) =>
    mutate((s) => {
      const category = find(s.categories, id, 'category')
      find(s.groups, input.groupId, 'category group')
      const name = cleanName(input.name, 'category name', 100)
      unique(s.categories.filter((c) => c.groupId === input.groupId), name, id)
      Object.assign(category, { groupId: input.groupId, name, hidden: input.hidden ?? false, sortOrder: input.sortOrder ?? 0 })
      return category
    }),
  categoryDelete: (id) =>
    mutate((s) => {
      find(s.categories, id, 'category')
      const used = s.transactions.some((t) => t.categoryId === id || t.splits.some((p) => p.categoryId === id))
      if (used) fail('transactions use this category; recategorize them or hide the category instead')
      s.categories = s.categories.filter((c) => c.id !== id)
      s.budget = s.budget.filter((b) => b.categoryId !== id)
      s.payees.forEach((p) => p.defaultCategoryId === id && (p.defaultCategoryId = null))
    }),

  payeeList: () => read((s) => [...s.payees].sort((a, b) => a.name.localeCompare(b.name))),
  payeeCreate: (input) =>
    mutate((s) => {
      const name = cleanName(input.name, 'payee name', 200)
      unique(s.payees, name)
      if (input.defaultCategoryId) find(s.categories, input.defaultCategoryId, 'category')
      const payee = { id: newId(), name, defaultCategoryId: input.defaultCategoryId ?? null }
      s.payees.push(payee)
      return payee
    }),
  payeeUpdate: (id, input) =>
    mutate((s) => {
      const payee = find(s.payees, id, 'payee')
      const name = cleanName(input.name, 'payee name', 200)
      unique(s.payees, name, id)
      if (input.defaultCategoryId) find(s.categories, input.defaultCategoryId, 'category')
      Object.assign(payee, { name, defaultCategoryId: input.defaultCategoryId ?? null })
      return payee
    }),
  payeeDelete: (id) =>
    mutate((s) => {
      find(s.payees, id, 'payee')
      s.payees = s.payees.filter((p) => p.id !== id)
      s.transactions.forEach((t) => t.payeeId === id && (t.payeeId = null))
    }),
  payeeMerge: (input) =>
    mutate((s) => {
      const target = find(s.payees, input.targetId, 'payee')
      const sources = [...new Set(input.sourceIds)]
      if (!sources.length || sources.length > 100) fail('choose 1–100 payees to merge')
      if (sources.includes(target.id)) fail('a payee cannot be merged into itself')
      const merged = sources.map((id) => find(s.payees, id, 'payee'))
      const move = (id: string | null) => (id && sources.includes(id) ? target.id : id)
      for (const t of s.transactions) {
        t.payeeId = move(t.payeeId)
        t.splits.forEach((p) => (p.payeeId = move(p.payeeId)))
      }
      s.schedules.forEach((x) => (x.payeeId = move(x.payeeId)))
      s.rules.forEach((r) => r.actions.forEach((a) => a.action === 'setPayee' && (a.payeeId = move(a.payeeId)!)))
      target.defaultCategoryId ??= merged.find((p) => p.defaultCategoryId)?.defaultCategoryId ?? null
      s.payees = s.payees.filter((p) => !sources.includes(p.id))
      return target
    }),
  payeeUsualCategory: (id) =>
    read((s) => {
      const payee = find(s.payees, id, 'payee')
      if (payee.defaultCategoryId) return payee.defaultCategoryId
      const recent = sortTransactions(s.transactions.filter((t) => t.payeeId === id && t.categoryId && !t.transferId)).slice(0, 50)
      const counts = new Map<string, { n: number; last: string }>()
      for (const t of recent) {
        const c = counts.get(t.categoryId!) ?? { n: 0, last: '' }
        counts.set(t.categoryId!, { n: c.n + 1, last: c.last > t.date ? c.last : t.date })
      }
      const best = [...counts].sort(([a, x], [b, y]) => y.n - x.n || (y.last > x.last ? 1 : y.last < x.last ? -1 : 0) || a.localeCompare(b))[0]
      return best?.[0] ?? null
    }),

  tagList: () => read((s) => [...s.tags].sort((a, b) => a.name.localeCompare(b.name))),
  tagCreate: (input) =>
    mutate((s) => {
      const name = cleanName(input.name, 'tag name', 60)
      unique(s.tags, name)
      const tag = { id: newId(), name, color: input.color?.toLowerCase() ?? null }
      s.tags.push(tag)
      return tag
    }),
  tagUpdate: (id, input) =>
    mutate((s) => {
      const tag = find(s.tags, id, 'tag')
      const name = cleanName(input.name, 'tag name', 60)
      unique(s.tags, name, id)
      Object.assign(tag, { name, color: input.color?.toLowerCase() ?? null })
      return tag
    }),
  tagDelete: (id) =>
    mutate((s) => {
      find(s.tags, id, 'tag')
      s.tags = s.tags.filter((t) => t.id !== id)
      s.transactions.forEach((t) => (t.tagIds = t.tagIds.filter((x) => x !== id)))
    }),

  transactionList: (filter: TransactionFilter = {}) =>
    read((s) => {
      const rows = matching(s, filter).filter(
        (t) => !filter.before || t.date < filter.before.date || (t.date === filter.before.date && t.id < filter.before.id),
      )
      const offset = filter.offset ?? 0
      return sortTransactions(rows).slice(offset, offset + Math.min(Math.max(filter.limit ?? 500, 1), 5000))
    }),
  transactionGet: (id) => read((s) => find(s.transactions, id, 'transaction')),
  transactionCreate: (input) =>
    mutate((s) => {
      const t = buildTransaction(s, fillFromRules(s, input), newId())
      s.transactions.push(t)
      return t
    }),
  transactionUpdate: (id, input) =>
    mutate((s) => {
      const old = find(s.transactions, id, 'transaction')
      if (old.transferId) fail('this is a transfer; edit it as a transfer')
      const t = buildTransaction(s, input, id)
      s.transactions = s.transactions.map((x) => (x.id === id ? t : x))
      return t
    }),
  transactionDelete: (id) =>
    mutate((s) => {
      const t = find(s.transactions, id, 'transaction')
      s.transactions = s.transactions.filter((x) => x.id !== id && (!t.transferId || x.transferId !== t.transferId))
    }),
  transferCreate: (input) =>
    mutate((s) => {
      const pair = buildTransfer(s, input, [newId(), newId()], newId())
      s.transactions.push(...pair)
      return pair
    }),
  transferUpdate: (transferId, input) =>
    mutate((s) => {
      const sides = s.transactions.filter((t) => t.transferId === transferId).sort((a, b) => a.amount - b.amount)
      if (sides.length !== 2) fail(`not found: transfer ${transferId}`)
      const pair = buildTransfer(s, input, [sides[0]!.id, sides[1]!.id], transferId)
      s.transactions = [...s.transactions.filter((t) => t.transferId !== transferId), ...pair]
      return pair
    }),

  transactionSummary: (filter: TransactionFilter = {}) =>
    read((s) => {
      const rows = matching(s, filter)
      const totals = new Map<string, TransactionSummary>()
      for (const t of rows) {
        const code = find(s.accounts, t.accountId, 'account').currency
        const sum = totals.get(code) ?? { currency: code, count: 0, income: 0, expense: 0, transfers: 0 }
        sum.count++
        if (t.transferId) sum.transfers += t.amount
        else if (t.amount > 0) sum.income += t.amount
        else sum.expense += t.amount
        totals.set(code, sum)
      }
      return [...totals.values()].sort((a, b) => a.currency.localeCompare(b.currency))
    }),
  transactionBulkUpdate: (change: BulkUpdate) =>
    mutate((s) => {
      checkBulk(change.ids)
      if (change.categoryId) find(s.categories, change.categoryId, 'category')
      if (change.payeeId) find(s.payees, change.payeeId, 'payee')
      for (const id of [...(change.addTagIds ?? []), ...(change.removeTagIds ?? [])]) find(s.tags, id, 'tag')
      const result: BulkResult = { changed: 0, skipped: 0 }
      for (const id of new Set(change.ids)) {
        const t = s.transactions.find((x) => x.id === id)
        if (!t) {
          result.skipped++
          continue
        }
        const wantsCategory = change.clearCategory || change.categoryId
        const plain = !t.transferId && t.splits.length === 0
        let changed = false
        if (wantsCategory && plain) {
          t.categoryId = change.clearCategory ? null : (change.categoryId ?? null)
          changed = true
        }
        if (change.clearPayee || change.payeeId) {
          t.payeeId = change.clearPayee ? null : (change.payeeId ?? null)
          changed = true
        }
        if (change.cleared) {
          const sides = t.transferId ? s.transactions.filter((x) => x.transferId === t.transferId) : [t]
          sides.forEach((x) => (x.cleared = change.cleared!))
          changed = true
        }
        if (change.addTagIds?.length || change.removeTagIds?.length) {
          const tags = new Set(t.tagIds)
          change.addTagIds?.forEach((x) => tags.add(x))
          change.removeTagIds?.forEach((x) => tags.delete(x))
          t.tagIds = [...tags].sort()
          changed = true
        }
        if (changed) result.changed++
        else if (wantsCategory) result.skipped++
      }
      return result
    }),
  transactionBulkDelete: (ids) =>
    mutate((s) => {
      checkBulk(ids)
      const result: BulkResult = { changed: 0, skipped: 0 }
      for (const id of new Set(ids)) {
        const t = s.transactions.find((x) => x.id === id)
        if (!t) {
          result.skipped++
          continue
        }
        s.transactions = s.transactions.filter((x) => x.id !== id && (!t.transferId || x.transferId !== t.transferId))
        result.changed++
      }
      return result
    }),
  accountReconcile: (input) =>
    mutate((s) => {
      const account = find(s.accounts, input.accountId, 'account')
      checkDate(input.statementDate, 'statement date')
      checkMinor(input.statementBalance, 'statement balance')
      const rows = s.transactions.filter((t) => t.accountId === account.id && t.date <= input.statementDate && t.cleared !== 'uncleared')
      const clearedBalance = account.openingBalance + rows.reduce((sum, t) => sum + t.amount, 0)
      if (clearedBalance !== input.statementBalance) {
        const decimals = currency(s, account.currency).decimals
        fail(`not saved: the cleared balance is ${formatMinor(clearedBalance, decimals)} but the statement says ${formatMinor(input.statementBalance, decimals)} (difference ${formatMinor(input.statementBalance - clearedBalance, decimals)}); mark the missing transactions as cleared first`)
      }
      const open = rows.filter((t) => t.cleared === 'cleared')
      open.forEach((t) => (t.cleared = 'reconciled'))
      return { reconciled: open.length, clearedBalance }
    }),

  balanceAccounts: (asOf) => read((s) => balances(s, asOf).map(({ type: _type, ...b }) => b)),
  balanceTotals: (asOf) =>
    read((s) => {
      const totals = new Map<string, CurrencyTotal>()
      for (const b of balances(s, asOf)) {
        const t = totals.get(b.currency) ?? { currency: b.currency, assets: 0, liabilities: 0, net: 0 }
        if (LIABILITY_TYPES.includes(b.type)) t.liabilities += b.balance
        else t.assets += b.balance
        t.net = t.assets + t.liabilities
        totals.set(b.currency, t)
      }
      return [...totals.values()].sort((a, b) => a.currency.localeCompare(b.currency))
    }),

  budgetMonth: (month) => read((s) => s.budget.filter((b) => b.month === month)),
  budgetSet: (entry) =>
    mutate((s) => {
      if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(entry.month)) fail(`month “${entry.month}” is not valid (YYYY-MM)`)
      find(s.categories, entry.categoryId, 'category')
      checkMinor(entry.assigned, 'assigned amount')
      s.budget = [...s.budget.filter((b) => !(b.month === entry.month && b.categoryId === entry.categoryId)), { ...entry }]
      return entry
    }),
  budgetView: (month) => read((s) => budgetView(s, month)),
  budgetMonthlySet: (month, amount) =>
    mutate((s) => {
      if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(month)) fail(`month “${month}” is not valid (YYYY-MM)`)
      const value = amount ?? 0
      checkMinor(value, 'monthly budget')
      if (value < 0) fail('the monthly budget cannot be negative')
      s.monthlyBudget = [...(s.monthlyBudget ?? []).filter((b) => b.fromMonth !== month), { fromMonth: month, amount: value }]
    }),
  budgetMonthlyHistory: (to, count) =>
    read((s) => {
      if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(to)) fail(`month “${to}” is not valid (YYYY-MM)`)
      if (!Number.isInteger(count) || count < 1 || count > 120) fail('ask for 1 to 120 months')
      const base = s.currencies.find((c) => c.isBase) ?? fail('no base currency')
      let from = to
      for (let i = 1; i < count; i++) from = previousMonth(from)
      const missing: Missing = { count: 0, currencies: new Set() }
      const months = ledgerMonths(s, to, missing, new Map())
      const amounts = monthlyAmounts(s, to)
      const latest = Object.keys(amounts).sort().at(-1)
      const amount = latest ? amounts[latest]! : 0
      return {
        currency: base.code,
        decimals: base.decimals,
        amount: amount > 0 ? amount : null,
        months: monthlyBudget(amounts, spentByMonth(months), from, to),
        missingRates: missing.count,
        missingCurrencies: [...missing.currencies].sort(),
      }
    }),
  budgetCopyLastMonth: (month) =>
    mutate((s) => {
      const previous = previousMonth(month)
      let copied = 0
      for (const p of s.budget.filter((b) => b.month === previous && b.assigned !== 0)) {
        const current = s.budget.find((b) => b.month === month && b.categoryId === p.categoryId)
        if (current?.assigned) continue
        if (current) current.assigned = p.assigned
        else s.budget.push({ month, categoryId: p.categoryId, assigned: p.assigned, rollover: p.rollover })
        copied++
      }
      return copied
    }),
  reportRun: (input) => read((s) => report(s, input)),
  insightsRun: (input) => read((s) => insights(s, input)),

  ruleList: () => read((s) => [...s.rules].sort((a, b) => a.position - b.position)),
  ruleCreate: (input) =>
    mutate((s) => {
      checkRule(s, input)
      const position = s.rules.reduce((max, r) => Math.max(max, r.position + 1), 0)
      const rule: Rule = { id: newId(), name: input.name.trim(), position, enabled: input.enabled ?? true, matchMode: input.matchMode ?? 'all', conditions: input.conditions, actions: input.actions }
      s.rules.push(rule)
      return rule
    }),
  ruleUpdate: (id, input) =>
    mutate((s) => {
      const rule = find(s.rules, id, 'rule')
      checkRule(s, input)
      Object.assign(rule, { name: input.name.trim(), enabled: input.enabled ?? true, matchMode: input.matchMode ?? 'all', conditions: input.conditions, actions: input.actions })
      return rule
    }),
  ruleDelete: (id) =>
    mutate((s) => {
      find(s.rules, id, 'rule')
      s.rules = s.rules.filter((r) => r.id !== id)
    }),
  ruleReorder: (ids) =>
    mutate((s) => {
      const same = ids.length === s.rules.length && [...ids].sort().join() === s.rules.map((r) => r.id).sort().join()
      if (!same) fail('the new order must list every rule exactly once')
      ids.forEach((id, position) => (find(s.rules, id, 'rule').position = position))
      return [...s.rules].sort((a, b) => a.position - b.position)
    }),

  scheduleList: () => read((s) => s.schedules),
  scheduleCreate: (input) =>
    mutate((s) => {
      find(s.accounts, input.accountId, 'account')
      const schedule = toSchedule(input, newId())
      s.schedules.push(schedule)
      return schedule
    }),
  scheduleUpdate: (id, input) =>
    mutate((s) => {
      find(s.schedules, id, 'schedule')
      find(s.accounts, input.accountId, 'account')
      const schedule = toSchedule(input, id)
      s.schedules = s.schedules.map((x) => (x.id === id ? schedule : x))
      return schedule
    }),
  scheduleDelete: (id) =>
    mutate((s) => {
      find(s.schedules, id, 'schedule')
      s.schedules = s.schedules.filter((x) => x.id !== id)
    }),

  rulePreview: (ruleId, input, fromDate, mode) =>
    read((s) => {
      checkRule(s, input)
      const position = ruleId ? find(s.rules, ruleId, 'rule').position : Number.MAX_SAFE_INTEGER
      const rule: Rule = { id: ruleId ?? 'preview', name: input.name, position, enabled: true, matchMode: input.matchMode ?? 'all', conditions: input.conditions, actions: input.actions }
      const earlier = sortedRules(s).filter((r) => r.enabled && r.position < position && r.id !== ruleId)
      return ruleChanges(s, rule, fromDate, mode, earlier)
    }),
  ruleApply: (id, fromDate, mode) =>
    mutate((s) => {
      const rule = find(s.rules, id, 'rule')
      const { changes, changed } = ruleChanges(s, rule, fromDate, mode, [], Infinity)
      for (const c of changes) {
        const t = find(s.transactions, c.transactionId, 'transaction')
        if (c.newPayeeId) t.payeeId = c.newPayeeId
        if (c.newCategoryId) t.categoryId = c.newCategoryId
        t.tagIds = [...new Set([...t.tagIds, ...c.addedTagIds])].sort()
      }
      return { changed, safetyBackup: null }
    }),
  scheduleUpcoming: (today, days) =>
    read((s) => {
      checkDate(today, 'today')
      const until = new Date(Date.parse(`${today}T00:00:00Z`) + days * 86_400_000).toISOString().slice(0, 10)
      const out: Occurrence[] = []
      for (const x of s.schedules) {
        if (!x.active || !x.nextDate) continue
        for (const d of new Recurrence(x.frequency, x.startDate, x.endDate).datesUntil(x.nextDate, until, 100))
          out.push({ scheduleId: x.id, name: x.name, accountId: x.accountId, transferAccountId: x.transferAccountId, amount: x.amount, payeeId: x.payeeId, categoryId: x.categoryId, date: d.date, dueDate: d.dueDate, overdue: d.dueDate < today, autoPost: x.autoPost })
      }
      return out.sort((a, b) => a.dueDate.localeCompare(b.dueDate) || a.name.localeCompare(b.name))
    }),
  schedulePost: (id, date, edit) =>
    mutate((s) => {
      const [schedule, series] = takeNext(s, id, date)
      if (edit?.date) checkDate(edit.date, 'date')
      const rows = postOne(s, schedule, edit?.date ?? series.due(date), edit?.amount ?? schedule.amount, edit?.notes ?? schedule.notes)
      schedule.nextDate = series.nextAfter(date)
      return rows
    }),
  scheduleSkip: (id, date) =>
    mutate((s) => {
      const [schedule, series] = takeNext(s, id, date)
      schedule.nextDate = series.nextAfter(date)
      return schedule
    }),
  scheduleAutoPost: (today, confirmGap = false) =>
    mutate((s) => {
      checkDate(today, 'today')
      const result = { posted: [] as Posted[], failed: [] as { scheduleId: string; name: string; error: string }[], clockBack: false, needsConfirmation: null as number | null, daysSinceLastRun: null as number | null, capped: false }
      const due = () =>
        s.schedules
          .filter((x) => x.active && x.autoPost && x.nextDate)
          .map((x) => ({ x, series: new Recurrence(x.frequency, x.startDate, x.endDate), dates: new Recurrence(x.frequency, x.startDate, x.endDate).datesUntil(x.nextDate!, today, 366) }))
          .filter((d) => d.dates.length)
      if (s.lastAutoPost) {
        const gap = Math.round((Date.parse(`${today}T00:00:00Z`) - Date.parse(`${s.lastAutoPost}T00:00:00Z`)) / 86_400_000)
        result.daysSinceLastRun = gap
        if (gap < 0) return { ...result, clockBack: true }
        const count = due().reduce((n, d) => n + d.dates.length, 0)
        if (gap > 45 && !confirmGap && count) return { ...result, needsConfirmation: count }
      }
      for (const { x, series, dates } of due()) {
        result.capped ||= dates.length >= 366
        const before = s.transactions.length
        try {
          for (const d of dates) {
            const [row] = postOne(s, x, d.dueDate)
            result.posted.push({ scheduleId: x.id, name: x.name, date: d.dueDate, amount: x.amount, transactionId: row!.id })
            x.nextDate = series.nextAfter(d.date)
          }
        } catch (e) {
          s.transactions.length = before
          result.failed.push({ scheduleId: x.id, name: x.name, error: e instanceof Error ? e.message : String(e) })
        }
      }
      s.lastAutoPost = today
      return result
    }),
}

function toAccount(store: Store, input: AccountInput, id: string): Account {
  const name = cleanName(input.name, 'account name', 100)
  unique(store.accounts, name, id)
  checkDate(input.openingDate, 'opening date')
  checkMinor(input.openingBalance ?? 0, 'opening balance')
  const c = currency(store, input.currency)
  if (!c.enabled) fail(`switch on ${c.code} in Settings → Currencies first`)
  if (input.onBudget && OFF_BUDGET_TYPES.includes(input.type)) fail('an emergency fund stays out of the budget')
  return {
    id,
    name,
    type: input.type,
    currency: input.currency,
    onBudget: input.onBudget,
    openingBalance: input.openingBalance ?? 0,
    openingDate: input.openingDate,
    archived: false,
    sortOrder: input.sortOrder ?? 0,
    notes: input.notes ?? '',
  }
}

/** Test hook: forget all preview data. */
export function __resetPreviewLedger(): void {
  localStorage.removeItem(PREVIEW_STORAGE_KEY)
}

