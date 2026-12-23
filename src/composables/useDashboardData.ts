import { inject, onScopeDispose, provide, ref, watch, type InjectionKey, type Ref } from 'vue'
import { monthToDateStart } from '@/lib/insights'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type BudgetView, type Insights, type MonthlyBudgetHistory, type Report, type Transaction } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

export interface DashboardData {
  insights: (from: string, to: string, account: string) => Promise<Insights>
  recent: (account: string) => Promise<Insights>
  budgetHistory: () => Promise<MonthlyBudgetHistory>
  report: (from: string, to: string) => Promise<Report>
  budget: () => Promise<BudgetView>
  transactions: () => Promise<Transaction[]>
}

const KEY: InjectionKey<DashboardData> = Symbol('dashboard-data')

/**
 * The data behind one open dashboard. Items asking for the same thing share one request; every
 * change to the ledger starts afresh, and nothing is kept once the page is left.
 */
export function provideDashboardData(): DashboardData {
  const api = ledgerBackend()
  const ledger = useLedgerStore()
  const cache = new Map<string, Promise<unknown>>()
  // `sync`: emptied before any item reacts to the same change.
  watch(() => ledger.revision, () => cache.clear(), { flush: 'sync' })
  onScopeDispose(() => cache.clear())

  function once<T>(key: string, run: () => Promise<T>): Promise<T> {
    const known = cache.get(key) as Promise<T> | undefined
    if (known) return known
    const request = ledger.load().then(run)
    cache.set(key, request)
    // A failed request is forgotten, so "Try again" asks again.
    request.catch(() => cache.get(key) === request && cache.delete(key))
    return request
  }

  const insights = (from: string, to: string, account: string) =>
    once(`insights ${from} ${to} ${account}`, () => api.insightsRun({ from, to, accountIds: account ? [account] : undefined }))

  const data: DashboardData = {
    insights,
    recent: (account) => insights(monthToDateStart(todayIso()), todayIso(), account),
    budgetHistory: () => once('budget-history', () => api.budgetMonthlyHistory(todayIso().slice(0, 7), 12)),
    report: (from, to) => once(`report ${from} ${to}`, () => api.reportRun({ from, to })),
    budget: () => once('budget', () => api.budgetView(todayIso().slice(0, 7))),
    transactions: () => once('transactions', () => api.transactionList({ limit: 6 })),
  }
  provide(KEY, data)
  return data
}

export function useDashboardData(): DashboardData {
  const data = inject(KEY)
  if (!data) throw new Error('useDashboardData needs provideDashboardData in a parent')
  return data
}

/**
 * Runs `query` once `ready`, again when what it reads or the ledger changes, and keeps only the
 * newest answer. `deps` names the settings the query depends on.
 */
export function useDashboardQuery<T>(query: () => Promise<T>, deps: () => unknown = () => null, ready: Ref<boolean> = ref(true)) {
  const ledger = useLedgerStore()
  const data = ref(null) as Ref<T | null>
  const loading = ref(true)
  const error = ref<string | null>(null)
  let ticket = 0

  async function load() {
    if (!ready.value) return
    const mine = ++ticket
    error.value = null
    try {
      const result = await query()
      if (mine === ticket) data.value = result
    } catch (e) {
      if (mine === ticket) error.value = errorMessage(e)
    } finally {
      if (mine === ticket) loading.value = false
    }
  }

  watch(deps, () => (loading.value = true), { flush: 'sync' })
  watch([deps, ready, () => ledger.revision], () => void load(), { immediate: true })
  return { data, loading, error, load }
}
