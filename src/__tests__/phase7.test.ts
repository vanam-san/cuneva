import { readFileSync } from 'node:fs'
import { beforeEach, describe, expect, it } from 'vitest'
import { DEFAULT_SETTINGS, sanitizeSettings } from '@/config/settings'
import { compute, monthly, nextMonth, previousMonth, spentShare, type MonthInput } from '@/lib/budget'
import { compactIndian, convertMinor, divideRate, formatIndian, groupDigits } from '@/lib/money'
import { isBudgetAlertId, planBudgetAlerts } from '@/services/alerts'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { formatMoney } from '@/stores/ledger'

/** The same hand-computed cases `cargo test` checks in `services::budget`. */
const cases = JSON.parse(readFileSync('src-tauri/tests/fixtures/budget-cases.json', 'utf8')) as {
  name: string
  categories: string[]
  months: Record<string, MonthInput>
  target: string
  expected: {
    toBudget: number
    carriedToBudget: number
    available: number
    overspent: number
    lines: Record<string, [number, number, number, number]>
    unbudgeted?: string[]
  }
}[]

describe('envelope budget (shared cases with Rust)', () => {
  it.each(cases.map((c) => [c.name, c] as const))('%s', (_name, c) => {
    const month = compute(c.categories, c.months, c.target)
    expect(month.toBudget).toBe(c.expected.toBudget)
    expect(month.carriedToBudget).toBe(c.expected.carriedToBudget)
    expect(month.available).toBe(c.expected.available)
    expect(month.overspent).toBe(c.expected.overspent)
    for (const [id, [carried, assigned, activity, available]] of Object.entries(c.expected.lines)) {
      const line = month.lines.find((l) => l.categoryId === id)
      expect(line, id).toBeDefined()
      expect([line!.carried, line!.assigned, line!.activity, line!.available], id).toEqual([carried, assigned, activity, available])
    }
  })

  it.each(cases.map((c) => [c.name, c] as const))('%s: which categories are budgeted', (_name, c) => {
    const month = compute(c.categories, c.months, c.target)
    for (const line of month.lines) expect(line.budgeted, line.categoryId).toBe(!(c.expected.unbudgeted ?? []).includes(line.categoryId))
  })

  it('steps months across years', () => {
    expect(previousMonth('2026-01')).toBe('2025-12')
    expect(nextMonth('2026-12')).toBe('2027-01')
  })

  it('reports how much of a category is spent', () => {
    expect(spentShare({ carried: 0, assigned: 10000, activity: -8000 })).toBe(0.8)
    expect(spentShare({ carried: 5000, assigned: 5000, activity: -12000 })).toBe(1.2)
    expect(spentShare({ carried: -2000, assigned: 2000, activity: -100 })).toBeNull()
  })
})

/** The same hand-computed cases `cargo test` checks in `services::budget::monthly`. */
const monthlyCases = JSON.parse(readFileSync('src-tauri/tests/fixtures/monthly-budget-cases.json', 'utf8')) as {
  name: string
  amounts: Record<string, number>
  spent: Record<string, number>
  from: string
  to: string
  expected: ReturnType<typeof monthly>
}[]

describe('monthly budget (shared cases with Rust)', () => {
  it.each(monthlyCases.map((c) => [c.name, c] as const))('%s', (_name, c) => {
    expect(monthly(c.amounts, c.spent, c.from, c.to)).toEqual(c.expected)
  })

  it('refuses a negative amount or a bad month', () => {
    expect(() => monthly({ '2026-01': -1 }, {}, '2026-01', '2026-01')).toThrow()
    expect(() => monthly({ '2026-1': 1 }, {}, '2026-01', '2026-01')).toThrow()
    expect(() => monthly({}, {}, '2026-13', '2026-01')).toThrow()
  })
})

describe('currency maths (matches src-tauri/src/money.rs)', () => {
  it('converts the gate cases', () => {
    expect(convertMinor(5000, 2, 2, '83.20')).toBe(416000) // $50 × 83.20 = ₹4,160.00
    expect(convertMinor(1500, 0, 2, '0.5575')).toBe(83625) // ¥1,500 (0 decimals) → ₹836.25
    expect(convertMinor(12345, 3, 2, '271.5')).toBe(335167) // KWD 12.345 (3 decimals), half-even
  })

  it('divides rates exactly, half to even', () => {
    expect(divideRate('90.50', '1.0850')).toBe('83.410138248848')
    expect(divideRate('2', '3')).toBe('0.666666666667')
    expect(divideRate('123456789012345', '7')).toBe('17636684144620.7143')
    expect(divideRate('1', '83.2')).toBe('0.012019230769')
  })

  it('groups digits the Indian way for rupees (D24)', () => {
    expect(groupDigits('123456789', 'indian')).toBe('12,34,56,789')
    expect(groupDigits('123456789', 'international')).toBe('123,456,789')
    expect(groupDigits('999', 'indian')).toBe('999')
    expect(formatIndian(12345678, 2)).toBe('₹1,23,456.78')
    expect(formatIndian(-5, 2)).toBe('-₹0.05')
    expect(formatMoney(12345678, 'INR', 2)).toBe('₹1,23,456.78')
    expect(compactIndian(12500000, 2)).toBe('₹1.3L')
    expect(compactIndian(250000000, 2)).toBe('₹25L')
    expect(compactIndian(1500000000, 2)).toBe('₹1.5Cr')
  })
})

describe('budget alerts', () => {
  const settings = { ...DEFAULT_SETTINGS.alerts }
  const name = () => 'Groceries'

  it('alerts once at 80% and once at 100%, and names nothing by default (D20)', () => {
    const shares = [
      { categoryId: 'a', share: 0.79 },
      { categoryId: 'b', share: 0.8 },
      { categoryId: 'c', share: 1.4 },
    ]
    const first = planBudgetAlerts('2026-12', shares, new Set(), settings, name)
    expect(first.map((a) => [a.key, a.level])).toEqual([
      ['2026-12|b|80', 80],
      ['2026-12|c|100', 100],
    ])
    expect(first.every((a) => !a.title.includes('Groceries') && isBudgetAlertId(a.id))).toBe(true)
    const sent = new Set(first.map((a) => a.key))
    expect(planBudgetAlerts('2026-12', shares, sent, settings, name)).toEqual([])
    // Going over 100% later still alerts once more; a new month starts again.
    expect(planBudgetAlerts('2026-12', [{ categoryId: 'b', share: 1 }], sent, settings, name).map((a) => a.key)).toEqual(['2026-12|b|100'])
    expect(planBudgetAlerts('2027-01', shares, sent, settings, name)).toHaveLength(2)
  })

  it('shows names only with details on, and nothing when switched off', () => {
    const shares = [{ categoryId: 'b', share: 0.9 }]
    expect(planBudgetAlerts('2026-12', shares, new Set(), { ...settings, showDetails: true }, name)[0]!.title).toContain('Groceries')
    expect(planBudgetAlerts('2026-12', shares, new Set(), { ...settings, budget: false }, name)).toEqual([])
  })

  it('keeps the setting through sanitizing', () => {
    expect(sanitizeSettings({ alerts: { budget: false } }).alerts.budget).toBe(false)
    expect(sanitizeSettings({}).alerts.budget).toBe(true)
  })
})

describe('preview ledger: currencies, budget and reports', () => {
  beforeEach(() => __resetPreviewLedger())

  async function setup() {
    const tree = await ledger.categoryTree()
    const expense = tree.find((g) => g.kind === 'expense')!.categories[0]!
    const income = tree.find((g) => g.kind === 'income')!.categories[0]!
    const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingBalance: 1000000, openingDate: '2026-01-01' })
    await ledger.currencySetEnabled('USD', true)
    const usd = await ledger.accountCreate({ name: 'Dollars', type: 'cash', currency: 'USD', onBudget: true, openingDate: '2026-01-01' })
    return { expense, income, bank, usd }
  }

  it('finds the rate in effect: saved, turned round, or through the base currency', async () => {
    await ledger.currencySetEnabled('USD', true)
    await ledger.currencySetEnabled('EUR', true)
    await ledger.rateSet({ fromCurrency: 'USD', date: '2026-01-01', rate: '83.20' })
    await ledger.rateSet({ fromCurrency: 'EUR', date: '2026-02-01', rate: '90.50' })
    expect(await ledger.rateInEffect('USD', 'INR', '2025-12-31')).toBeNull()
    expect(await ledger.rateInEffect('USD', 'INR', '2026-03-01')).toMatchObject({ rate: '83.2', date: '2026-01-01', source: 'direct' })
    expect(await ledger.rateInEffect('INR', 'USD', '2026-03-01')).toMatchObject({ rate: '0.012019230769', source: 'inverse' })
    expect(await ledger.rateInEffect('EUR', 'USD', '2026-03-01')).toMatchObject({ rate: '1.087740384615', date: '2026-01-01', source: 'cross' })
  })

  it('budgets in rupees and counts amounts that have no rate (D23)', async () => {
    const { expense, income, bank, usd } = await setup()
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-03-01', amount: 5000000, categoryId: income.id })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-03-05', amount: -200000, categoryId: expense.id })
    await ledger.transactionCreate({ accountId: usd.id, date: '2026-03-06', amount: -1000, categoryId: expense.id })
    await ledger.budgetSet({ month: '2026-03', categoryId: expense.id, assigned: 500000, rollover: true })

    let view = await ledger.budgetView('2026-03')
    expect(view.currency).toBe('INR')
    expect(view.missingRates).toBe(1)
    expect(view.missingCurrencies).toEqual(['USD'])
    expect(view.lines.find((l) => l.categoryId === expense.id)).toMatchObject({ assigned: 500000, activity: -200000, available: 300000 })
    // The salary is this month's income; the opening balance (₹10,000, January) is carried in.
    expect(view.income).toBe(5000000)
    expect(view.carriedToBudget).toBe(1000000)
    expect(view.toBudget).toBe(1000000 + 5000000 - 500000)

    await ledger.rateSet({ fromCurrency: 'USD', date: '2026-03-01', rate: '83.20' })
    view = await ledger.budgetView('2026-03')
    expect(view.missingRates).toBe(0)
    expect(view.lines.find((l) => l.categoryId === expense.id)!.activity).toBe(-200000 - 83200)
  })

  it('keeps a monthly budget and carries only what is left (D27)', async () => {
    const { expense, bank } = await setup()
    const other = (await ledger.categoryTree()).find((g) => g.kind === 'expense')!.categories[1]!
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-03-05', amount: -250000, categoryId: expense.id })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-04-05', amount: -370000, categoryId: other.id })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-05-05', amount: -100000, categoryId: expense.id })
    expect((await ledger.budgetView('2026-03')).monthly).toBeNull()
    await ledger.budgetMonthlySet('2026-03', 300000)
    expect((await ledger.budgetView('2026-03')).monthly).toEqual({ month: '2026-03', amount: 300000, carried: 0, available: 300000, spent: 250000, left: 50000 })
    expect((await ledger.budgetView('2026-04')).monthly).toMatchObject({ carried: 50000, available: 350000, spent: 370000, left: -20000 })
    expect((await ledger.budgetView('2026-05')).monthly).toMatchObject({ carried: 0, available: 300000, left: 200000 })
    // Nothing was assigned to these categories: their spending is not an overspend.
    expect((await ledger.budgetView('2026-04')).overspent).toBe(0)
    const history = await ledger.budgetMonthlyHistory('2026-05', 12)
    expect(history.amount).toBe(300000)
    expect(history.months.map((m) => m.month)).toEqual(['2026-03', '2026-04', '2026-05'])
    await ledger.budgetMonthlySet('2026-05', null)
    expect((await ledger.budgetView('2026-05')).monthly).toBeNull()
    expect((await ledger.budgetMonthlyHistory('2026-05', 12)).amount).toBeNull()
    await expect(ledger.budgetMonthlySet('2026-05', -1)).rejects.toThrow()
    await expect(ledger.budgetMonthlyHistory('2026-05', 0)).rejects.toThrow()
  })

  it('copies last month only into categories with nothing assigned', async () => {
    const { expense } = await setup()
    const other = (await ledger.categoryTree()).find((g) => g.kind === 'expense')!.categories[1]!
    await ledger.budgetSet({ month: '2026-02', categoryId: expense.id, assigned: 100, rollover: true })
    await ledger.budgetSet({ month: '2026-02', categoryId: other.id, assigned: 200, rollover: false })
    await ledger.budgetSet({ month: '2026-03', categoryId: other.id, assigned: 999, rollover: false })
    expect(await ledger.budgetCopyLastMonth('2026-03')).toBe(1)
    const march = await ledger.budgetMonth('2026-03')
    expect(march.find((b) => b.categoryId === expense.id)?.assigned).toBe(100)
    expect(march.find((b) => b.categoryId === other.id)?.assigned).toBe(999)
  })

  it('reports totals that match the transaction summary, at each date’s rate', async () => {
    const { expense, income, bank, usd } = await setup()
    await ledger.rateSet({ fromCurrency: 'USD', date: '2026-01-01', rate: '83.20' })
    await ledger.rateSet({ fromCurrency: 'USD', date: '2026-02-01', rate: '84.00' })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-01-10', amount: 3000000, categoryId: income.id })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-01-12', amount: -100000, categoryId: expense.id })
    await ledger.transactionCreate({ accountId: usd.id, date: '2026-01-15', amount: -5000, categoryId: expense.id })
    await ledger.transactionCreate({ accountId: usd.id, date: '2026-02-15', amount: -5000, categoryId: expense.id })
    // Transfers are not income or expense.
    await ledger.transferCreate({ fromAccountId: bank.id, toAccountId: usd.id, date: '2026-02-20', amount: 840000, rate: '0.011904761905' })

    const r = await ledger.reportRun({ from: '2026-01-01', to: '2026-02-28' })
    const inr = (await ledger.transactionSummary({ fromDate: '2026-01-01', toDate: '2026-02-28', accountId: bank.id }))[0]!
    expect(r.income).toBe(inr.income)
    // Rupee spending plus $50 at 83.20 (Jan) and $50 at 84.00 (Feb): a rate change affects only later dates.
    expect(r.expense).toBe(-100000 - 416000 - 420000)
    expect(r.months.map((m) => m.expense)).toEqual([-100000 - 416000, -420000])
    expect(r.spending).toEqual([{ categoryId: expense.id, amount: 100000 + 416000 + 420000 }])
    expect(r.missingRates).toBe(0)
    const last = r.netWorth.at(-1)!
    expect(last.date).toBe('2026-02-28')
    // Rupees: ₹10,000 + ₹30,000 − ₹1,000 − ₹8,400. Dollars: −$50 − $50 + $100 received = $0.
    expect(last.net).toBe(1000000 + 3000000 - 100000 - 840000)
  })

  it('refuses a reversed range', async () => {
    await expect(ledger.reportRun({ from: '2026-03-01', to: '2026-02-01' })).rejects.toThrow(/after/)
  })
})
