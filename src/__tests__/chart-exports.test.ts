import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createMemoryHistory, createRouter } from 'vue-router'
import ReportsPage from '@/pages/reports/ReportsPage.vue'
import VisualizationsPage from '@/pages/visualizations/VisualizationsPage.vue'
import { buildRoutes } from '@/router/routes'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'

/**
 * Pins what every chart draws and exports. The snapshot was recorded from the pages before
 * their charts moved into the shared catalogue, so a difference means a chart changed.
 */
const saved: [string, string][] = []
vi.mock('@/lib/export', async (original) => ({
  ...(await original<typeof import('@/lib/export')>()),
  downloadText: vi.fn(async (name: string, text: string) => {
    saved.push([name, text])
    return null
  }),
}))

async function seed() {
  const tree = await ledger.categoryTree()
  const spend = tree.filter((g) => g.kind === 'expense').flatMap((g) => g.categories)
  const income = tree.find((g) => g.kind === 'income')!.categories[0]!
  const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
  const card = await ledger.accountCreate({ name: 'Card', type: 'credit', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
  const shop = await ledger.payeeCreate({ name: 'Corner shop' })
  const tag = await ledger.tagCreate({ name: 'home' })
  for (let m = 1; m <= 6; m++) {
    const month = `2026-0${m}`
    await ledger.transactionCreate({ accountId: bank.id, date: `${month}-01`, amount: 9000000 + m, categoryId: income.id })
    for (let c = 0; c < 9; c++) {
      await ledger.transactionCreate({
        accountId: c % 2 ? card.id : bank.id,
        date: `${month}-0${c + 1}`,
        amount: -(10000 * (c + 1) + m * 100),
        categoryId: spend[c % spend.length]!.id,
        payeeId: c % 3 ? shop.id : null,
        tagIds: c === 4 ? [tag.id] : [],
      })
    }
  }
  await ledger.transactionCreate({ accountId: bank.id, date: '2026-06-10', amount: -12345 })
  await ledger.budgetMonthlySet('2026-05', 400000)
}

async function open(page: unknown, path: string): Promise<VueWrapper> {
  const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
  await router.push(path)
  const w = mount(page as typeof ReportsPage, { global: { plugins: [router], stubs: { EChart: true } }, attachTo: document.body })
  await flushPromises()
  return w
}

const plain = (v: unknown) => JSON.parse(JSON.stringify(v))
const charts = (w: VueWrapper) =>
  w.findAllComponents({ name: 'EChart' }).map((c) => ({ label: c.props('label'), option: plain(c.props('option')) }))
const csvButtons = (w: VueWrapper) => w.findAll('button').filter((b) => b.text() === 'CSV')

describe('chart exports', () => {
  beforeEach(async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: new Date('2026-06-15T06:00:00Z') })
    vi.stubGlobal('IntersectionObserver', undefined)
    __resetPreviewLedger()
    setActivePinia(createPinia())
    saved.length = 0
    await seed()
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('keeps every visualization and its CSV as it was', async () => {
    const w = await open(VisualizationsPage, '/visualizations')
    expect(csvButtons(w)).toHaveLength(10)
    for (const b of csvButtons(w)) await b.trigger('click')
    await flushPromises()
    const byName = <T,>(list: T[], key: (t: T) => string) => [...list].sort((a, b) => key(a).localeCompare(key(b)))
    expect(byName(saved, (s) => s[0])).toMatchSnapshot('csv')
    expect(byName(charts(w), (c) => c.label)).toMatchSnapshot('charts')
    w.unmount()
  })

  it('gives every spending category its own bar, with nothing folded away', async () => {
    const spend = (await ledger.categoryTree()).filter((g) => g.kind === 'expense').flatMap((g) => g.categories)
    const bank = (await ledger.accountList(true))[0]!
    for (const c of spend) await ledger.transactionCreate({ accountId: bank.id, date: '2026-06-12', amount: -5000, categoryId: c.id })
    const w = await open(ReportsPage, '/reports')
    const { option, label } = charts(w)[0]! as { option: { yAxis: { data: string[] }; series: { type: string; data: { value: number }[] }[] }; label: string }
    expect(option.series[0]!.type).toBe('bar')
    // Every category, plus the spending that has none.
    expect([...option.yAxis.data].sort()).toEqual([...spend.map((c) => c.name), 'No category'].sort())
    expect(label).not.toContain('Everything else')
    const values = option.series[0]!.data.map((d) => d.value)
    expect(values).toEqual([...values].sort((a, b) => a - b))
    w.unmount()
  })

  it('keeps every report chart and its CSV as it was', async () => {
    const w = await open(ReportsPage, '/reports')
    const drawn = []
    for (const name of ['Spending', 'Income vs expense', 'Cash flow', 'Net worth', 'Trends']) {
      await w.findAll('[role="tab"]').find((t) => t.text() === name)!.trigger('mousedown', { button: 0 })
      await flushPromises()
      drawn.push(...charts(w))
      await csvButtons(w)[0]!.trigger('click')
    }
    await flushPromises()
    expect(saved).toHaveLength(5)
    // Within a month the preview orders trends by random ID, so that file is compared as a set of rows.
    const rows = saved.map(([name, text]) => [name, name.includes('trends') ? text.split(/\r?\n/).sort() : text])
    expect(rows).toMatchSnapshot('csv')
    expect(drawn).toMatchSnapshot('charts')
    w.unmount()
  })
})
