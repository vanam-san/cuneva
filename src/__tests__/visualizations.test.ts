import { readFileSync } from 'node:fs'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createMemoryHistory, createRouter } from 'vue-router'
import { NAV_SECTIONS } from '@/config/navigation'
import {
  EVERYTHING_ELSE,
  LEFT_OVER,
  MIDDLE,
  OVERSPENT,
  foldTop,
  monthToDate,
  monthlyBudgetSeries,
  previousRange,
  sankey,
  spendingTree,
  weekdayAverages,
  type CategoryLookup,
} from '@/lib/insights'
import { todayIso } from '@/lib/register'
import VisualizationsPage from '@/pages/visualizations/VisualizationsPage.vue'
import { buildRoutes } from '@/router/routes'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'

const CATS: Record<string, { name: string; groupName: string }> = {
  salary: { name: 'Salary', groupName: 'Income' },
  bonus: { name: 'Bonus', groupName: 'Income' },
  rent: { name: 'Rent', groupName: 'Housing' },
  power: { name: 'Electricity', groupName: 'Housing' },
  food: { name: 'Groceries', groupName: 'Food' },
}
const lookup: CategoryLookup = (id) => (id ? CATS[id] : undefined)

/** Money in and out at a node, to check both sides of every node add up. */
function balanceAt(links: { source: string; target: string; value: number }[], node: string) {
  const into = links.filter((l) => l.target === node).reduce((t, l) => t + l.value, 0)
  const out = links.filter((l) => l.source === node).reduce((t, l) => t + l.value, 0)
  return into - out
}

describe('chart data for the Visualizations page', () => {
  it('keeps the largest slices and folds the rest into “Everything else”', () => {
    const list = [5, 1, 4, 0, 3, 2].map((value, i) => ({ name: `n${i}`, value }))
    expect(foldTop(list, 3)).toEqual([
      { name: 'n0', value: 5 },
      { name: 'n2', value: 4 },
      { name: 'n4', value: 3 },
      { name: EVERYTHING_ELSE, value: 3 },
    ])
    expect(foldTop(list.slice(0, 2), 3)).toHaveLength(2)
  })

  it('draws a Sankey whose sides add up, with what was left over', () => {
    const f = sankey(
      [
        { categoryId: 'salary', amount: 85000 },
        { categoryId: null, amount: 15000 },
      ],
      [
        { categoryId: 'rent', amount: 30000 },
        { categoryId: 'power', amount: 5000 },
        { categoryId: 'food', amount: 18000 },
        { categoryId: null, amount: 2000 },
      ],
      lookup,
      false,
    )
    expect(f).toMatchObject({ income: 100000, spent: 55000, balance: 45000 })
    expect(f.links.filter((l) => l.source === MIDDLE).map((l) => [l.target, l.value])).toEqual([
      ['Housing', 35000],
      ['Food', 18000],
      ['No category', 2000],
      [LEFT_OVER, 45000],
    ])
    expect(f.links.find((l) => l.target === MIDDLE && l.source === 'Other income')?.value).toBe(15000)
    expect(balanceAt(f.links, MIDDLE)).toBe(0)
    expect(new Set(f.nodes.map((n) => n.name)).size).toBe(f.nodes.length)
  })

  it('shows overspending as a source, and categories in detail', () => {
    const f = sankey([{ categoryId: 'salary', amount: 10000 }], [{ categoryId: 'rent', amount: 12000 }, { categoryId: 'power', amount: 3000 }], lookup, true)
    expect(f.balance).toBe(-5000)
    expect(f.nodes.find((n) => n.name === OVERSPENT)?.role).toBe('short')
    expect(f.links.find((l) => l.source === OVERSPENT)?.value).toBe(5000)
    expect(f.links.filter((l) => l.source === MIDDLE).map((l) => l.target)).toEqual(['Rent', 'Electricity'])
    expect(balanceAt(f.links, MIDDLE)).toBe(0)
    expect(f.nodes.some((n) => n.name === LEFT_OVER)).toBe(false)
  })

  it('folds a long tail of spending into “Everything else” on the right', () => {
    const many = Array.from({ length: 12 }, (_, i) => ({ categoryId: `c${i}`, amount: 1000 - i }))
    const f = sankey([{ categoryId: 'salary', amount: 20000 }], many, () => undefined, true)
    const right = f.links.filter((l) => l.source === MIDDLE && l.target !== LEFT_OVER)
    // Unknown ids read "Deleted category", so they share one node; still one link each way.
    expect(right.length).toBeLessThanOrEqual(9)
    expect(balanceAt(f.links, MIDDLE)).toBe(0)
  })

  it('is empty when nothing came in or went out', () => {
    expect(sankey([], [], lookup, false)).toMatchObject({ nodes: [], links: [], balance: 0 })
  })

  it('nests categories inside their groups, largest first', () => {
    const tree = spendingTree(
      [
        { categoryId: 'food', amount: 18000 },
        { categoryId: 'rent', amount: 30000 },
        { categoryId: 'power', amount: 5000 },
        { categoryId: 'salary', amount: -100 }, // a refund larger than spending: left out
      ],
      lookup,
    )
    expect(tree.map((g) => [g.name, g.value])).toEqual([
      ['Housing', 35000],
      ['Food', 18000],
    ])
    expect(tree[0]!.children!.map((c) => c.name)).toEqual(['Rent', 'Electricity'])
  })

  it('averages each weekday over every day of the range, Monday first', () => {
    // 2026-01-05 is a Monday; two weeks, spending only on the first Monday and both Sundays.
    const days = [
      { date: '2026-01-05', income: 0, spent: 1000 },
      { date: '2026-01-11', income: 0, spent: 300 },
      { date: '2026-01-18', income: 0, spent: 500 },
    ]
    expect(weekdayAverages(days, '2026-01-05', '2026-01-18')).toEqual([500, 0, 0, 0, 0, 0, 400])
  })

  it('runs month-to-date totals for this month, last month and the 3-month average', () => {
    const days = [
      { date: '2026-03-02', income: 0, spent: 100 },
      { date: '2026-02-01', income: 0, spent: 300 },
      { date: '2026-02-28', income: 0, spent: 30 },
      { date: '2026-01-01', income: 0, spent: 600 },
      { date: '2025-12-31', income: 0, spent: 900 },
    ]
    const m = monthToDate(days, '2026-03-03')
    expect(m.current).toEqual([0, 100, 100])
    expect(m.previous[0]).toBe(300)
    // February has 28 days: its total holds on the 29th to the 31st.
    expect(m.previous.slice(27)).toEqual([330, 330, 330, 330])
    expect(m.average[0]).toBe(300) // (300 + 600 + 0) / 3
    expect(m.average[30]).toBe(610) // (330 + 600 + 900) / 3
  })

  it('lays the monthly budget over a steady run of months, with gaps where it was off', () => {
    const s = monthlyBudgetSeries(
      [
        { month: '2026-01', amount: 1000, carried: 0, available: 1000, spent: 1200, left: -200 },
        { month: '2026-03', amount: 1000, carried: 0, available: 1000, spent: 600, left: 400 },
      ],
      '2026-03',
      4,
    )
    expect(s.months).toEqual(['2025-12', '2026-01', '2026-02', '2026-03'])
    expect(s.available).toEqual([null, 1000, null, 1000])
    expect(s.spent).toEqual([null, 1200, null, 600])
    expect(s.carriedOut).toEqual([null, 0, null, 400])
    expect(s.over).toEqual([false, true, false, false])
  })

  it('compares with the range of the same length just before', () => {
    expect(previousRange('2026-03-01', '2026-03-31')).toEqual({ from: '2026-01-29', to: '2026-02-28' })
    expect(previousRange('2026-01-01', '2026-01-01')).toEqual({ from: '2025-12-31', to: '2025-12-31' })
  })
})

describe('preview ledger: insights', () => {
  beforeEach(() => __resetPreviewLedger())

  it('agrees with the report and narrows to one account', async () => {
    const tree = await ledger.categoryTree()
    const expense = tree.find((g) => g.kind === 'expense')!.categories[0]!
    const income = tree.find((g) => g.kind === 'income')!.categories[0]!
    const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const cash = await ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const shop = await ledger.payeeCreate({ name: 'Corner shop' })
    const home = await ledger.tagCreate({ name: 'home' })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-01-10', amount: 3000000, categoryId: income.id })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-01-12', amount: -100000, categoryId: expense.id, payeeId: shop.id, tagIds: [home.id] })
    await ledger.transactionCreate({ accountId: cash.id, date: '2026-02-03', amount: -5000 })
    await ledger.transactionCreate({ accountId: bank.id, date: '2026-02-04', amount: 7000 })
    await ledger.transferCreate({ fromAccountId: bank.id, toAccountId: cash.id, date: '2026-02-20', amount: 50000 })

    const i = await ledger.insightsRun({ from: '2026-01-01', to: '2026-02-28' })
    const r = await ledger.reportRun({ from: '2026-01-01', to: '2026-02-28' })
    expect(i.spending).toEqual(r.spending)
    expect(i.income).toEqual([
      { categoryId: income.id, amount: 3000000 },
      { categoryId: null, amount: 7000 },
    ])
    expect(i.days.reduce((t, d) => t + d.spent, 0)).toBe(105000)
    expect(i.payees).toEqual([
      { id: shop.id, name: 'Corner shop', amount: 100000 },
      { id: null, name: '', amount: 5000 },
    ])
    expect(i.tags).toEqual([{ id: home.id, name: 'home', amount: 100000 }])
    expect(i.months).toEqual(['2026-01', '2026-02'])
    const net = r.netWorth.map((p) => p.net)
    expect(i.months.map((_, n) => i.accounts.reduce((t, a) => t + a.balances[n]!, 0))).toEqual(net)

    const only = await ledger.insightsRun({ from: '2026-01-01', to: '2026-02-28', accountIds: [cash.id] })
    expect(only.spending).toEqual([{ categoryId: null, amount: 5000 }])
    expect(only.accounts.map((a) => a.accountId)).toEqual([cash.id])
    expect(only.accounts[0]!.balances).toEqual([0, 45000])
    await expect(ledger.insightsRun({ from: '2026-03-01', to: '2026-02-01' })).rejects.toThrow(/after/)
  })
})

describe('Visualizations page', () => {
  beforeEach(() => {
    __resetPreviewLedger()
    setActivePinia(createPinia())
    // Draw every card straight away (the page waits for a card to scroll into view).
    vi.stubGlobal('IntersectionObserver', undefined)
  })
  afterEach(() => vi.unstubAllGlobals())

  it('is in the sidebar after Reports, and under More on a phone', () => {
    const ids = NAV_SECTIONS.map((s) => s.id)
    expect(ids.indexOf('visualizations')).toBe(ids.indexOf('reports') + 1)
    expect(NAV_SECTIONS.find((s) => s.id === 'visualizations')?.mobilePrimary).toBeFalsy()
  })

  it('shows every chart with an empty state on a new ledger', async () => {
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/visualizations')
    const page = mount(VisualizationsPage, { global: { plugins: [router], stubs: { EChart: true } }, attachTo: document.body })
    await flushPromises()
    const text = document.body.textContent ?? ''
    for (const title of ['Where the money went', 'This month so far', 'Monthly budget', 'Spending by group', 'Daily spending', 'Top payees', 'Spending by tag', 'Spending by weekday', 'Income sources', 'Account balances']) {
      expect(text).toContain(title)
    }
    expect(text).toContain('Nothing to show for this period.')
    expect(text).toContain('No monthly budget in the last 12 months.')
    expect(text).not.toContain('could not be made')
    page.unmount()
  })

  it('draws the Sankey once there is income and spending', async () => {
    const tree = await ledger.categoryTree()
    const expense = tree.find((g) => g.kind === 'expense')!.categories[0]!
    const income = tree.find((g) => g.kind === 'income')!.categories[0]!
    const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const today = todayIso()
    await ledger.transactionCreate({ accountId: bank.id, date: today, amount: 100000, categoryId: income.id })
    await ledger.transactionCreate({ accountId: bank.id, date: today, amount: -40000, categoryId: expense.id })
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/visualizations')
    const page = mount(VisualizationsPage, { global: { plugins: [router], stubs: { EChart: true } }, attachTo: document.body })
    await flushPromises()
    const flow = page.findAllComponents({ name: 'EChart' })[0]!
    expect(flow.attributes('label')).toMatch(/Where the money went: .*1,000.* in, .*400.* spent\. .*Left over/)
    expect(document.body.textContent).toContain('Left over')
    page.unmount()
  })

  it('draws the monthly budget, and its line on this month so far', async () => {
    const tree = await ledger.categoryTree()
    const expense = tree.find((g) => g.kind === 'expense')!.categories[0]!
    const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const today = todayIso()
    await ledger.transactionCreate({ accountId: bank.id, date: today, amount: -40000, categoryId: expense.id })
    await ledger.budgetMonthlySet(today.slice(0, 7), 100000)
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/visualizations')
    const page = mount(VisualizationsPage, { global: { plugins: [router], stubs: { EChart: true } }, attachTo: document.body })
    await flushPromises()
    const labels = page.findAllComponents({ name: 'EChart' }).map((c) => c.attributes('label') ?? '')
    expect(labels.find((l) => l.startsWith('Spent this month so far'))).toMatch(/Monthly budget: .*1,000/)
    expect(labels.find((l) => l.startsWith('Monthly budget, last 12 months'))).toMatch(/1 month with a budget, 0 over\. .*400.* spent of .*1,000/)
    expect(document.body.textContent).not.toContain('No monthly budget in the last 12 months.')
    page.unmount()
  })

  it('keeps the Sankey module in the Visualizations page, out of the shared chart setup', () => {
    expect(readFileSync('src/lib/echarts.ts', 'utf8')).not.toContain('Sankey')
    expect(readFileSync('src/pages/visualizations/VisualizationsPage.vue', 'utf8')).toContain('use([SankeyChart])')
  })
})
