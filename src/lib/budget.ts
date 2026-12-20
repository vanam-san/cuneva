/**
 * Envelope budget maths, mirroring `src-tauri/src/services/budget.rs` for the browser preview.
 * Rust is the source of truth; both run the shared cases in
 * `src-tauri/tests/fixtures/budget-cases.json`.
 *
 * Per expense category and month: carried = last month's available when last month's rollover
 * was on, else 0; available = carried + assigned + activity. To budget = last month's To
 * budget + what last month gave back (rollover off) + income − assigned (D22).
 * A category with nothing assigned and nothing carried in is unbudgeted that month: never
 * overspent, and its spending is taken from next month's To budget (D27).
 * `monthly` works out the optional overall monthly budget (D27).
 * Amounts are integer minor units; sums stay well inside Number.MAX_SAFE_INTEGER.
 */

import type { BudgetLine, MonthlyBudgetMonth } from '@/services/ledger'

export interface MonthInput {
  income?: number
  assigned?: Record<string, number>
  rollover?: Record<string, boolean>
  activity?: Record<string, number>
}

export interface BudgetMonth {
  month: string
  carriedToBudget: number
  income: number
  assigned: number
  activity: number
  available: number
  toBudget: number
  overspent: number
  lines: BudgetLine[]
}

function monthIndex(month: string): number {
  const match = /^(\d{4})-(\d{2})$/.exec(month)
  const m = match ? Number(match[2]) : 0
  if (!match || m < 1 || m > 12) throw new Error(`month “${month}” is not valid (YYYY-MM)`)
  return Number(match[1]) * 12 + m - 1
}

function monthText(index: number): string {
  return `${String(Math.floor(index / 12)).padStart(4, '0')}-${String((index % 12) + 1).padStart(2, '0')}`
}

export function previousMonth(month: string): string {
  return monthText(monthIndex(month) - 1)
}

export function nextMonth(month: string): string {
  return monthText(monthIndex(month) + 1)
}

export function compute(expenseCategories: readonly string[], months: Record<string, MonthInput>, target: string): BudgetMonth {
  const targetIndex = monthIndex(target)
  const first = Math.min(targetIndex, ...Object.keys(months).map(monthIndex))
  const known = [...new Set(expenseCategories)].sort()
  const isKnown = new Set(known)
  const available = new Map(known.map((c) => [c, 0]))
  const rollover = new Map(known.map((c) => [c, true]))
  const budgeted = new Map(known.map((c) => [c, false]))
  let toBudget = 0
  let result: BudgetMonth | null = null

  for (let index = first; index <= targetIndex; index++) {
    const month = monthText(index)
    const input = months[month] ?? {}
    let givenBack = 0
    const carried = new Map<string, number>()
    for (const cat of known) {
      const last = available.get(cat)!
      if (rollover.get(cat) && budgeted.get(cat)) carried.set(cat, last)
      else {
        carried.set(cat, 0)
        givenBack += last
      }
    }
    for (const [cat, on] of Object.entries(input.rollover ?? {})) if (isKnown.has(cat)) rollover.set(cat, on)
    const carriedToBudget = toBudget + givenBack
    let assignedTotal = 0
    let activityTotal = 0
    let availableTotal = 0
    let overspent = 0
    const lines: BudgetLine[] = []
    for (const cat of known) {
      const assigned = input.assigned?.[cat] ?? 0
      const activity = input.activity?.[cat] ?? 0
      const hasMoney = assigned !== 0 || carried.get(cat)! !== 0
      budgeted.set(cat, hasMoney)
      const value = carried.get(cat)! + assigned + activity
      available.set(cat, value)
      assignedTotal += assigned
      activityTotal += activity
      availableTotal += value
      if (hasMoney && value < 0) overspent++
      if (index === targetIndex) lines.push({ categoryId: cat, carried: carried.get(cat)!, assigned, activity, available: value, rollover: rollover.get(cat)!, budgeted: hasMoney })
    }
    for (const [cat, amount] of Object.entries(input.assigned ?? {})) if (!isKnown.has(cat)) assignedTotal += amount
    toBudget = carriedToBudget + (input.income ?? 0) - assignedTotal
    if (index === targetIndex) {
      result = { month, carriedToBudget, income: input.income ?? 0, assigned: assignedTotal, activity: activityTotal, available: availableTotal, toBudget, overspent, lines }
    }
  }
  if (!result) throw new Error(`month “${target}” is not valid`)
  return result
}

/**
 * The overall monthly budget for every month from `from` to `to` in which it is on (D27),
 * mirroring `services::budget::monthly`. `amounts`: month → amount from that month on (0 turns
 * it off); `spent`: month → what was spent. Each month gets its amount plus what was left the
 * month before; an overspend is not carried.
 */
export function monthly(amounts: Record<string, number>, spent: Record<string, number>, from: string, to: string): MonthlyBudgetMonth[] {
  const fromIndex = monthIndex(from)
  const toIndex = monthIndex(to)
  const settings = new Map<number, number>()
  for (const [month, amount] of Object.entries(amounts)) {
    if (amount < 0) throw new Error('the monthly budget cannot be negative')
    settings.set(monthIndex(month), amount)
  }
  if (!settings.size) return []
  const out: MonthlyBudgetMonth[] = []
  let amount = 0
  let lastLeft: number | null = null
  for (let index = Math.min(...settings.keys()); index <= toIndex; index++) {
    amount = settings.get(index) ?? amount
    if (amount === 0) {
      lastLeft = null
      continue
    }
    const carried: number = lastLeft !== null && lastLeft > 0 ? lastLeft : 0
    const available: number = amount + carried
    const month = monthText(index)
    const monthSpent = spent[month] ?? 0
    const left: number = available - monthSpent
    lastLeft = left
    if (index >= fromIndex) out.push({ month, amount, carried, available, spent: monthSpent, left })
  }
  return out
}

/** Spending level of one category for the 80% and 100% alerts: null when nothing was budgeted. */
export function spentShare(line: Pick<BudgetLine, 'carried' | 'assigned' | 'activity'>): number | null {
  const funds = line.carried + line.assigned
  if (funds <= 0) return null
  const spent = -line.activity
  return spent <= 0 ? 0 : spent / funds
}
