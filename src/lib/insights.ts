/**
 * Chart data for the Visualizations page, worked out from `Insights` (amounts stay in minor
 * units of the base currency; only labels are formatted elsewhere). Pure functions, so they
 * are tested on their own.
 */
import type { CategoryAmount, DayFlow, Insights, MonthlyBudgetMonth } from '@/services/ledger'

export const EVERYTHING_ELSE = 'Everything else'

export interface Slice {
  name: string
  value: number
}

/** The `limit` largest, plus one "Everything else" slice for the rest (when there is a rest). */
export function foldTop(list: Slice[], limit: number): Slice[] {
  const positive = list.filter((s) => s.value > 0).sort((a, b) => b.value - a.value)
  if (positive.length <= limit) return positive
  const rest = positive.slice(limit).reduce((sum, s) => sum + s.value, 0)
  return [...positive.slice(0, limit), { name: EVERYTHING_ELSE, value: rest }]
}

export interface CategoryInfo {
  name: string
  groupName: string
}

export type CategoryLookup = (id: string | null) => CategoryInfo | undefined

const NO_CATEGORY = 'No category'

function label(lookup: CategoryLookup, id: string | null, deleted = 'Deleted category'): string {
  if (!id) return NO_CATEGORY
  return lookup(id)?.name ?? deleted
}

function groupLabel(lookup: CategoryLookup, id: string | null): string {
  if (!id) return NO_CATEGORY
  return lookup(id)?.groupName ?? 'Deleted category'
}

export interface SankeyNode {
  name: string
  /** Which column it sits in, to colour it: money in, the middle, spending, or what was left. */
  role: 'source' | 'middle' | 'spending' | 'left' | 'short'
}

export interface SankeyLink {
  source: string
  target: string
  value: number
}

export interface SankeyData {
  nodes: SankeyNode[]
  links: SankeyLink[]
  income: number
  spent: number
  /** Income minus spending: positive is left over, negative is overspent. */
  balance: number
}

export const MIDDLE = 'Income'
export const LEFT_OVER = 'Left over'
export const OVERSPENT = 'Overspent'

/**
 * Money in (by income category) flowing through one "Income" node out to spending (by
 * category group, or by category with `detail`), plus "Left over" when income was larger or an
 * "Overspent" source when spending was. Both sides always add up. Each side keeps at most
 * `limit` nodes and folds the rest into "Everything else".
 */
export function sankey(income: CategoryAmount[], spending: CategoryAmount[], lookup: CategoryLookup, detail: boolean, limit = 8): SankeyData {
  const sum = (by: Map<string, number>, name: string, value: number) => by.set(name, (by.get(name) ?? 0) + value)
  const sources = new Map<string, number>()
  for (const i of income) if (i.amount > 0) sum(sources, i.categoryId ? label(lookup, i.categoryId) : 'Other income', i.amount)
  const targets = new Map<string, number>()
  for (const s of spending) if (s.amount > 0) sum(targets, detail ? label(lookup, s.categoryId) : groupLabel(lookup, s.categoryId), s.amount)
  const left = foldTop([...sources].map(([name, value]) => ({ name, value })), limit)
  const right = foldTop([...targets].map(([name, value]) => ({ name, value })), limit)
  const totalIn = left.reduce((t, s) => t + s.value, 0)
  const totalOut = right.reduce((t, s) => t + s.value, 0)
  const balance = totalIn - totalOut
  // A name used on both sides ("Everything else") would make a loop; ECharts needs unique names.
  const leftName = (n: string) => (n === EVERYTHING_ELSE ? 'Other income' : n)
  const rightName = (n: string) => (left.some((s) => leftName(s.name) === n) || n === MIDDLE ? `${n} (spent)` : n)
  const nodes: SankeyNode[] = []
  const links: SankeyLink[] = []
  const addNode = (name: string, role: SankeyNode['role']) => {
    if (!nodes.some((n) => n.name === name)) nodes.push({ name, role })
  }
  for (const s of left) {
    addNode(leftName(s.name), 'source')
    const existing = links.find((l) => l.source === leftName(s.name))
    if (existing) existing.value += s.value
    else links.push({ source: leftName(s.name), target: MIDDLE, value: s.value })
  }
  if (balance < 0) {
    addNode(OVERSPENT, 'short')
    links.push({ source: OVERSPENT, target: MIDDLE, value: -balance })
  }
  if (totalIn > 0 || totalOut > 0) addNode(MIDDLE, 'middle')
  for (const s of right) {
    addNode(rightName(s.name), 'spending')
    links.push({ source: MIDDLE, target: rightName(s.name), value: s.value })
  }
  if (balance > 0) {
    addNode(LEFT_OVER, 'left')
    links.push({ source: MIDDLE, target: LEFT_OVER, value: balance })
  }
  return { nodes, links, income: totalIn, spent: totalOut, balance }
}

export interface TreeNode {
  name: string
  value: number
  children?: TreeNode[]
}

/** Spending as category groups holding their categories, largest first. */
export function spendingTree(spending: CategoryAmount[], lookup: CategoryLookup): TreeNode[] {
  const groups = new Map<string, TreeNode>()
  for (const s of spending) {
    if (s.amount <= 0) continue
    const group = groupLabel(lookup, s.categoryId)
    const node = groups.get(group) ?? { name: group, value: 0, children: [] }
    groups.set(group, node)
    node.value += s.amount
    node.children!.push({ name: label(lookup, s.categoryId), value: s.amount })
  }
  const list = [...groups.values()].sort((a, b) => b.value - a.value)
  for (const g of list) g.children!.sort((a, b) => b.value - a.value)
  return list
}

const DAY_MS = 86_400_000

function utc(date: string): number {
  return Date.parse(`${date}T00:00:00Z`)
}

/** Every date from `from` to `to`, inclusive. */
export function dateRange(from: string, to: string): string[] {
  const out: string[] = []
  for (let t = utc(from); t <= utc(to); t += DAY_MS) out.push(new Date(t).toISOString().slice(0, 10))
  return out
}

export const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'] as const

/** Average spending on each weekday (Monday first), counting days with nothing spent. */
export function weekdayAverages(days: DayFlow[], from: string, to: string): number[] {
  const spent = new Map(days.map((d) => [d.date, d.spent]))
  const totals = [0, 0, 0, 0, 0, 0, 0]
  const counts = [0, 0, 0, 0, 0, 0, 0]
  for (const date of dateRange(from, to)) {
    const day = (new Date(utc(date)).getUTCDay() + 6) % 7
    totals[day]! += spent.get(date) ?? 0
    counts[day]!++
  }
  return totals.map((t, i) => (counts[i] ? Math.round(t / counts[i]!) : 0))
}

export interface MonthToDate {
  /** Day of the month, 1 to 31. */
  days: number[]
  /** Spent so far this month, up to today (shorter than `days`). */
  current: number[]
  /** Last month's running total. */
  previous: number[]
  /** The running total averaged over the three months before this one. */
  average: number[]
}

function shiftMonth(month: string, by: number): string {
  const [y, m] = month.split('-').map(Number) as [number, number]
  const d = new Date(Date.UTC(y, m - 1 + by, 1))
  return d.toISOString().slice(0, 7)
}

function daysIn(month: string): number {
  const [y, m] = month.split('-').map(Number) as [number, number]
  return new Date(Date.UTC(y, m, 0)).getUTCDate()
}

/** First day of the month three months before `today`'s, the start `monthToDate` needs. */
export function monthToDateStart(today: string): string {
  return `${shiftMonth(today.slice(0, 7), -3)}-01`
}

/**
 * Running spending total by day of month: this month up to `today`, last month, and the
 * average of the three months before this one. A shorter month holds its total on later days.
 */
export function monthToDate(days: DayFlow[], today: string): MonthToDate {
  const spent = new Map(days.map((d) => [d.date, d.spent]))
  const running = (month: string, until: number) => {
    const out: number[] = []
    let total = 0
    const last = daysIn(month)
    for (let d = 1; d <= until; d++) {
      if (d <= last) total += spent.get(`${month}-${String(d).padStart(2, '0')}`) ?? 0
      out.push(total)
    }
    return out
  }
  const month = today.slice(0, 7)
  const length = 31
  const back = [1, 2, 3].map((n) => running(shiftMonth(month, -n), length))
  return {
    days: Array.from({ length }, (_, i) => i + 1),
    current: running(month, Number(today.slice(8, 10))),
    previous: back[0]!,
    average: back[0]!.map((_, i) => Math.round((back[0]![i]! + back[1]![i]! + back[2]![i]!) / 3)),
  }
}

/** The range of the same length just before `from`..`to`, to compare with. */
export function previousRange(from: string, to: string): { from: string; to: string } {
  const length = Math.round((utc(to) - utc(from)) / DAY_MS) + 1
  const end = utc(from) - DAY_MS
  const iso = (t: number) => new Date(t).toISOString().slice(0, 10)
  return { from: iso(end - (length - 1) * DAY_MS), to: iso(end) }
}

/** Totals for the summary tiles. */
export function totals(i: Insights): { income: number; spent: number; balance: number } {
  const income = i.income.reduce((t, s) => t + s.amount, 0)
  const spent = i.spending.reduce((t, s) => t + s.amount, 0)
  return { income, spent, balance: income - spent }
}

export interface MonthlyBudgetSeries {
  /** `YYYY-MM`, oldest first: every month asked for, whether the budget was on or not. */
  months: string[]
  /** Amount + carried in; null in a month with no monthly budget. */
  available: (number | null)[]
  spent: (number | null)[]
  /** What was left and carried into the next month (an overspend carries nothing). */
  carriedOut: (number | null)[]
  over: boolean[]
}

/**
 * The monthly budget chart (D27): the `count` months ending with `to`, with gaps where the
 * monthly budget was off, so the axis stays a steady run of months.
 */
export function monthlyBudgetSeries(months: MonthlyBudgetMonth[], to: string, count: number): MonthlyBudgetSeries {
  const byMonth = new Map(months.map((m) => [m.month, m]))
  const axis = Array.from({ length: count }, (_, i) => shiftMonth(to, i - count + 1))
  const rows = axis.map((m) => byMonth.get(m) ?? null)
  return {
    months: axis,
    available: rows.map((r) => r?.available ?? null),
    spent: rows.map((r) => r?.spent ?? null),
    carriedOut: rows.map((r) => (r ? Math.max(0, r.left) : null)),
    over: rows.map((r) => !!r && r.left < 0),
  }
}
