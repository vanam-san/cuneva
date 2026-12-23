import { DOMWrapper, flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { CHARTS } from '@/config/charts'
import {
  DASHBOARDS_STORAGE_KEY,
  MAX_DASHBOARDS,
  MAX_ITEMS,
  PANELS,
  fillRows,
  moved,
  newItem,
  sanitizeDashboards,
} from '@/lib/dashboards'
import { periodRange } from '@/lib/period'
import DashboardPage from '@/pages/dashboard/DashboardPage.vue'
import VisualizationsPage from '@/pages/visualizations/VisualizationsPage.vue'
import { buildRoutes } from '@/router/routes'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { useDashboardsStore } from '@/stores/dashboards'

beforeEach(() => {
  localStorage.clear()
  __resetPreviewLedger()
  setActivePinia(createPinia())
  vi.stubGlobal('IntersectionObserver', undefined)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

describe('periods', () => {
  it('counts the current month in “last n months”', () => {
    expect(periodRange('month', '2026-02-10')).toEqual({ from: '2026-02-01', to: '2026-02-10' })
    expect(periodRange('3m', '2026-02-10')).toEqual({ from: '2025-12-01', to: '2026-02-10' })
    expect(periodRange('12m', '2026-02-10')).toEqual({ from: '2025-03-01', to: '2026-02-10' })
    expect(periodRange('ytd', '2026-02-10')).toEqual({ from: '2026-01-01', to: '2026-02-10' })
  })
})

describe('layout', () => {
  it('stretches a half-width item that would sit alone in its row', () => {
    expect(fillRows([false, false])).toEqual([false, false])
    expect(fillRows([false, true, false, false])).toEqual([true, true, false, false])
    expect(fillRows([false, false, false])).toEqual([false, false, true])
    expect(fillRows([true])).toEqual([true])
    expect(fillRows([])).toEqual([])
  })

  it('moves an entry, and stops at both ends', () => {
    expect(moved(['a', 'b', 'c'], 0, 1)).toEqual(['b', 'a', 'c'])
    expect(moved(['a', 'b', 'c'], 2, -1)).toEqual(['a', 'c', 'b'])
    expect(moved(['a', 'b'], 0, -1)).toEqual(['a', 'b'])
    expect(moved(['a', 'b'], 1, 1)).toEqual(['a', 'b'])
  })
})

describe('saved dashboards', () => {
  it('gives back the default when nothing is readable', () => {
    for (const raw of [null, 'x', [], {}, { dashboards: [] }, { dashboards: [null, 3, { name: 'No items' }] }]) {
      const s = sanitizeDashboards(raw)
      expect(s.dashboards.map((d) => d.name)).toEqual(['Overview'])
      expect(s.active).toBe(s.dashboards[0]!.id)
      expect(s.dashboards[0]!.items.map((i) => i.kind)).toEqual(['figures', 'month-to-date', 'report-spending', 'budget', 'upcoming', 'recent'])
    }
  })

  it('leaves out items it does not know and keeps the rest', () => {
    const s = sanitizeDashboards({
      version: 9,
      active: 'gone',
      dashboards: [
        {
          id: 'a',
          name: '  Trips  ',
          items: [
            { id: '1', kind: 'chart-from-the-future' },
            { id: '2', kind: 'payees', period: 'ytd', account: 'acc', wide: true, title: 'Shops' },
            { id: '2', kind: 'flow', period: 'never', account: 7, wide: 'yes' },
            'broken',
          ],
        },
      ],
    })
    expect(s.active).toBe('a')
    expect(s.dashboards[0]!.name).toBe('Trips')
    const [payees, flow, ...rest] = s.dashboards[0]!.items
    expect(rest).toEqual([])
    expect(payees).toEqual({ id: '2', kind: 'payees', title: 'Shops', period: 'ytd', account: 'acc', wide: true, detail: false })
    expect(flow).toMatchObject({ kind: 'flow', period: '6m', account: '', wide: true })
    expect(flow!.id).not.toBe('2')
  })

  it('keeps to the limits', () => {
    const items = Array.from({ length: MAX_ITEMS + 5 }, () => ({ kind: 'recent' }))
    const s = sanitizeDashboards({ dashboards: Array.from({ length: MAX_DASHBOARDS + 5 }, (_, i) => ({ id: `d${i}`, name: 'x', items })) })
    expect(s.dashboards).toHaveLength(MAX_DASHBOARDS)
    expect(s.dashboards[0]!.items).toHaveLength(MAX_ITEMS)
  })
})

describe('dashboards store', () => {
  it('writes nothing until something changes, then survives a restart', async () => {
    const store = useDashboardsStore()
    expect(localStorage.getItem(DASHBOARDS_STORAGE_KEY)).toBeNull()
    store.create('Trips')
    store.addItem(store.active.id, newItem('payees', { period: '3m', title: 'Shops' }))
    await nextTick()
    setActivePinia(createPinia())
    const again = useDashboardsStore()
    expect(again.dashboards.map((d) => d.name)).toEqual(['Overview', 'Trips'])
    expect(again.active.name).toBe('Trips')
    expect(again.active.items[0]).toMatchObject({ kind: 'payees', period: '3m', title: 'Shops' })
  })

  it('duplicates, renames, reorders, resets and deletes', () => {
    const store = useDashboardsStore()
    const first = store.active.id
    const copy = store.duplicate(first)!
    expect(store.active.name).toBe('Overview copy')
    const ids = store.dashboards.flatMap((d) => d.items.map((i) => i.id))
    expect(new Set(ids).size).toBe(ids.length)
    store.rename(copy, ' Mine ')
    store.move(copy, -1)
    expect(store.dashboards.map((d) => d.name)).toEqual(['Mine', 'Overview'])
    store.removeItem(copy, store.active.items[0]!.id)
    expect(store.active.items).toHaveLength(5)
    expect(store.dashboards[1]!.items).toHaveLength(6)
    store.reset(copy)
    expect(store.active.items).toHaveLength(6)
    store.remove(copy)
    expect(store.active.id).toBe(first)
    store.remove(first)
    expect(store.dashboards).toHaveLength(1)
  })

  it('refuses more than the limits', () => {
    const store = useDashboardsStore()
    for (let i = 0; i < MAX_DASHBOARDS + 3; i++) store.create(`d${i}`)
    expect(store.dashboards).toHaveLength(MAX_DASHBOARDS)
    expect(store.create('one more')).toBeNull()
    const id = store.active.id
    for (let i = 0; i < MAX_ITEMS; i++) expect(store.addItem(id, newItem('tags'))).toBe(true)
    expect(store.addItem(id, newItem('tags'))).toBe(false)
  })
})

async function open(page: unknown, path = '/'): Promise<VueWrapper> {
  const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
  await router.push(path)
  const w = mount(page as typeof DashboardPage, { global: { plugins: [router], stubs: { EChart: true } }, attachTo: document.body })
  // The charts are a lazy chunk.
  await vi.dynamicImportSettled()
  await flushPromises()
  return w
}
const body = () => new DOMWrapper(document.body)
const button = (label: string) => {
  const found = body().findAll('button').find((b) => b.attributes('aria-label') === label || b.text() === label)
  if (!found) throw new Error(`no button “${label}”`)
  return found
}
const kinds = (w: VueWrapper) => w.findAll('[data-item]').map((i) => i.attributes('data-item'))

async function spend() {
  const expense = (await ledger.categoryTree()).find((g) => g.kind === 'expense')!.categories[0]!
  const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
  await ledger.transactionCreate({ accountId: bank.id, date: periodRange('month').to, amount: -40000, categoryId: expense.id })
  return bank
}

describe('Dashboard page', () => {
  it('starts with the overview', async () => {
    await spend()
    const w = await open(DashboardPage)
    for (const t of ['To budget', 'Net worth', 'This month so far', 'Spending by category', 'Budget this month', 'Upcoming', 'Recent transactions']) expect(w.text()).toContain(t)
    expect(w.findAllComponents({ name: 'EChart' })).toHaveLength(2)
    expect(w.findAll('[aria-label^="Remove "]')).toHaveLength(0)
    w.unmount()
  })

  it('shows every kind of item it offers', async () => {
    await spend()
    const store = useDashboardsStore()
    store.create('Everything')
    const all = [...PANELS.map((p) => p.id), ...CHARTS.map((c) => c.id)]
    for (const kind of all) store.addItem(store.active.id, newItem(kind))
    const w = await open(DashboardPage)
    expect(kinds(w)).toEqual(all)
    for (const { title } of [...PANELS, ...CHARTS]) if (title !== 'Key figures') expect(w.text(), title).toContain(title)
    // Every chart settled: drawn, or saying that there is nothing to show.
    const charts = w.findAllComponents({ name: 'CatalogueChart' })
    expect(charts).toHaveLength(CHARTS.length)
    expect(charts.every((c) => c.props('loading') === false)).toBe(true)
    w.unmount()
  })

  it('asks once for charts of the same period and account', async () => {
    const store = useDashboardsStore()
    store.create('Shared')
    for (const kind of ['payees', 'tags', 'groups', 'weekdays'] as const) store.addItem(store.active.id, newItem(kind))
    store.addItem(store.active.id, newItem('payees', { period: '3m' }))
    const run = vi.spyOn(ledger, 'insightsRun')
    const w = await open(DashboardPage)
    expect(run).toHaveBeenCalledTimes(2)
    w.unmount()
  })

  it('reorders, removes and adds items in edit mode', async () => {
    const w = await open(DashboardPage)
    await button('Edit').trigger('click')
    expect(button('Move Key figures up').attributes('disabled')).toBeDefined()
    await button('Move Key figures down').trigger('click')
    expect(kinds(w).slice(0, 2)).toEqual(['month-to-date', 'figures'])
    await button('Remove Recent transactions').trigger('click')
    expect(kinds(w)).not.toContain('recent')
    await button('Add').trigger('click')
    await flushPromises()
    await button('Add Top payees').trigger('click')
    await button('Add Top payees').trigger('click')
    await flushPromises()
    expect(kinds(w).slice(-2)).toEqual(['payees', 'payees'])
    expect(document.body.textContent).toContain('Added 2 times.')
    w.unmount()
  })

  it('creates a dashboard from the empty state up', async () => {
    const store = useDashboardsStore()
    store.create('Fresh')
    const w = await open(DashboardPage)
    expect(w.text()).toContain('This dashboard is empty')
    await button('Add the first item').trigger('click')
    await flushPromises()
    await button('Add Upcoming').trigger('click')
    await flushPromises()
    expect(kinds(w)).toEqual(['upcoming'])
    w.unmount()
  })

  it('says when a chart’s account was deleted, and never shows all accounts instead', async () => {
    const store = useDashboardsStore()
    store.create('Old')
    store.addItem(store.active.id, newItem('payees', { account: 'gone', title: 'Old card' }))
    const run = vi.spyOn(ledger, 'insightsRun')
    const w = await open(DashboardPage)
    expect(w.text()).toContain('Old card')
    expect(w.text()).toContain('This account was deleted.')
    expect(run).not.toHaveBeenCalled()
    await button('Choose another account').trigger('click')
    await flushPromises()
    expect(document.body.textContent).toContain('Item settings')
    w.unmount()
  })

  it('offers to try again when a chart cannot be loaded', async () => {
    await spend()
    const store = useDashboardsStore()
    store.create('One')
    store.addItem(store.active.id, newItem('payees'))
    const run = vi.spyOn(ledger, 'insightsRun').mockRejectedValueOnce(new Error('disk trouble'))
    const w = await open(DashboardPage)
    expect(w.text()).toContain('disk trouble')
    await button('Try again').trigger('click')
    await flushPromises()
    expect(run).toHaveBeenCalledTimes(2)
    expect(w.findAllComponents({ name: 'EChart' })).toHaveLength(1)
    w.unmount()
  })
})

describe('Add to dashboard', () => {
  it('puts a visualization on the dashboard, with a title of its own', async () => {
    const store = useDashboardsStore()
    const w = await open(VisualizationsPage, '/visualizations')
    await button('Add Top payees to a dashboard').trigger('click')
    await flushPromises()
    await body().find('#item-title').setValue('Shops')
    await body().find('#item-form').trigger('submit')
    await flushPromises()
    expect(store.active.items.at(-1)).toMatchObject({ kind: 'payees', title: 'Shops', period: '6m', account: '' })
    w.unmount()
  })
})
