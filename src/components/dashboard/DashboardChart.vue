<script setup lang="ts">
import { computed, ref } from 'vue'
import CatalogueChart from '@/components/charts/CatalogueChart.vue'
import MissingRates from '@/components/dashboard/MissingRates.vue'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { useChartContext, type ChartScope } from '@/composables/useChartContext'
import { useDashboardData, useDashboardQuery } from '@/composables/useDashboardData'
import { useSeen } from '@/composables/useSeen'
import { chartInfo, type ChartId } from '@/config/charts'
import type { DashboardItem } from '@/lib/dashboards'
import { periodLabel, periodRange } from '@/lib/period'
import { useLedgerStore } from '@/stores/ledger'

/** One chart on a dashboard: loads its own data once it comes near the screen. */
const props = defineProps<{ item: DashboardItem & { kind: ChartId } }>()
const emit = defineEmits<{ configure: [] }>()

const ledger = useLedgerStore()
const source = useDashboardData()
const root = ref<HTMLElement>()
const seen = useSeen(root)

const info = computed(() => chartInfo(props.item.kind))
/** A chart never falls back to all accounts by itself: its totals would mislead. */
const accountGone = computed(() => !!props.item.account && ledger.loaded && !ledger.accountById.has(props.item.account))

const { data, loading, error, load } = useDashboardQuery<ChartScope | null>(
  async () => {
    await ledger.load()
    if (accountGone.value) return null
    const { account, detail, period } = props.item
    const range = periodRange(info.value.period ? period : 'month')
    const scope: ChartScope = { insights: null, recent: null, budget: null, report: null, ...range, account, detail }
    switch (info.value.source) {
      case 'insights':
        return { ...scope, insights: await source.insights(range.from, range.to, account) }
      case 'report':
        return { ...scope, report: await source.report(range.from, range.to) }
      case 'budget':
        return { ...scope, budget: await source.budgetHistory() }
      case 'month': {
        const [recent, budget] = await Promise.all([source.recent(account), source.budgetHistory()])
        return { ...scope, recent, budget }
      }
    }
  },
  () => [props.item.kind, props.item.period, props.item.account, props.item.detail].join(' '),
  seen,
)

const blank: ChartScope = { insights: null, recent: null, budget: null, report: null, ...periodRange('month'), account: '', detail: false }
const context = useChartContext(() => data.value ?? blank)
const title = computed(() => props.item.title || info.value.title)
const scopeText = computed(() =>
  [info.value.period ? periodLabel(props.item.period) : '', props.item.account ? (ledger.accountById.get(props.item.account)?.name ?? '') : ''].filter(Boolean).join(' · '),
)
/** Months with no rate count for the source the chart is drawn from. */
const drawnFrom = computed(() => data.value?.insights ?? data.value?.recent ?? data.value?.report ?? data.value?.budget ?? null)
</script>

<template>
  <div ref="root" class="min-w-0">
    <Card v-if="accountGone || error" class="h-full">
      <CardHeader><CardTitle class="text-base">{{ title }}</CardTitle></CardHeader>
      <CardContent v-if="accountGone" class="space-y-3 text-sm">
        <p>This account was deleted.</p>
        <Button size="sm" variant="outline" @click="emit('configure')">Choose another account</Button>
      </CardContent>
      <CardContent v-else class="flex flex-wrap items-center gap-2 text-sm" role="alert">
        <span class="text-destructive">{{ error }}</span>
        <Button size="sm" variant="outline" @click="load">Try again</Button>
      </CardContent>
    </Card>
    <CatalogueChart v-else class="h-full" :chart="item.kind" :context="context" :title="title" :scope="scopeText" :loading="loading || !data">
      <MissingRates class="mt-3 px-2 sm:px-0" :sources="[drawnFrom]" />
    </CatalogueChart>
  </div>
</template>
