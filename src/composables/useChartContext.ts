import { computed, type ComputedRef } from 'vue'
import type { ChartContext, ChartData } from '@/components/charts/chartViews'
import { useChartTheme } from '@/composables/useChartTheme'
import { todayIso } from '@/lib/register'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

export interface ChartScope extends ChartData {
  from: string
  to: string
  account: string
  detail: boolean
}

/** Adds the names, currency and colours a chart needs to its data. */
export function useChartContext(scope: () => ChartScope): ComputedRef<ChartContext> {
  const ledger = useLedgerStore()
  const theme = useChartTheme()
  return computed(() => ({
    ...scope(),
    theme: theme.value,
    today: todayIso(),
    baseCurrency: ledger.baseCurrency,
    category: (id) => {
      const c = id ? ledger.categoryById.get(id) : undefined
      return c ? { name: c.name, groupName: c.groupName } : undefined
    },
    accountName: (id) => ledger.accountById.get(id)?.name ?? 'Deleted account',
    formatMoney,
  }))
}
