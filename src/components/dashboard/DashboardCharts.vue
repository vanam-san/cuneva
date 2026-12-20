<script setup lang="ts">
import { ArrowRightIcon } from '@lucide/vue'
import type { EChartsOption } from 'echarts'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import EChart from '@/components/charts/EChart.vue'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import { useChartTheme } from '@/composables/useChartTheme'
import { cssVarColor } from '@/lib/cssColor'
import { foldTop, monthToDate, monthToDateStart } from '@/lib/insights'
import { compactIndian, formatMinor } from '@/lib/money'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type CategoryAmount, type Insights } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

/**
 * Two small charts for the dashboard: this month's spending by category, and the running total
 * against last month. Loaded on its own after the dashboard, so the charting code never
 * delays the first screen.
 */
const props = defineProps<{
  /** This month's spending by category, from the dashboard's report. */
  spending: CategoryAmount[]
  /** This month's monthly budget (amount + carried in, D27), drawn as a line; null when none is set. */
  budgetLine?: number | null
}>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const theme = useChartTheme()

const data = ref<Insights | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)

async function load() {
  error.value = null
  try {
    const today = todayIso()
    data.value = await api.insightsRun({ from: monthToDateStart(today), to: today })
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

onMounted(load)
watch(() => ledger.revision, () => void load())

const cur = computed(() => data.value?.currency ?? ledger.baseCurrency)
const dec = computed(() => data.value?.decimals ?? 2)
const money = (minor: number) => formatMoney(minor, cur.value, dec.value)
const axisLabel = (minor: number) => (cur.value === 'INR' ? compactIndian(minor, dec.value) : formatMinor(Math.round(minor), dec.value))

/** This month's spending by category: five largest, the rest together. */
const slices = computed(() =>
  foldTop(
    props.spending.map((s) => ({ name: s.categoryId ? (ledger.categoryById.get(s.categoryId)?.name ?? 'Deleted category') : 'No category', value: s.amount })),
    5,
  ),
)

const mtd = computed(() => monthToDate(data.value?.days ?? [], todayIso()))

const pieOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'item', valueFormatter: (v) => money(Number(v)) },
  legend: { type: 'scroll', bottom: 0 },
  series: [
    {
      type: 'pie',
      radius: ['42%', '70%'],
      center: ['50%', '42%'],
      itemStyle: { borderColor: theme.value.background, borderWidth: 2 },
      label: { show: false },
      data: slices.value,
    },
  ],
}))

const lineOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'axis', valueFormatter: (v) => money(Number(v)) },
  legend: { top: 0 },
  grid: { left: 8, right: 12, top: 32, bottom: 4, containLabel: true },
  xAxis: { type: 'category', data: mtd.value.days.map(String), boundaryGap: false },
  yAxis: { type: 'value', axisLabel: { formatter: (v: number) => axisLabel(v) } },
  series: [
    { name: 'This month', type: 'line', data: mtd.value.current, showSymbol: false, lineStyle: { width: 2.5 }, color: theme.value.primary },
    { name: 'Last month', type: 'line', data: mtd.value.previous, showSymbol: false, lineStyle: { type: [8, 4] }, color: theme.value.palette[1] },
    ...(props.budgetLine == null
      ? []
      : [{ name: 'Monthly budget', type: 'line' as const, data: mtd.value.days.map(() => props.budgetLine), showSymbol: false, lineStyle: { type: 'dashed' as const, width: 1.5 }, color: cssVarColor('--destructive', '#dc2626') }]),
  ],
}))
</script>

<template>
  <div class="grid gap-6 lg:grid-cols-2">
    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-2">
        <div class="space-y-1.5">
          <CardTitle class="text-base">This month so far</CardTitle>
          <CardDescription>{{ budgetLine == null ? 'Running total spent, against last month.' : 'Running total spent, against last month and your monthly budget.' }}</CardDescription>
        </div>
        <RouterLink to="/visualizations" class="text-muted-foreground flex items-center gap-1 text-sm underline-offset-4 hover:underline">
          Visualizations <ArrowRightIcon class="size-4" aria-hidden="true" />
        </RouterLink>
      </CardHeader>
      <CardContent>
        <Skeleton v-if="loading" class="h-52 w-full" />
        <p v-else-if="error" class="text-destructive text-sm">{{ error }}</p>
        <p v-else-if="!mtd.current.some(Boolean) && !mtd.previous.some(Boolean)" class="text-muted-foreground py-10 text-center text-sm">Nothing spent this month or last.</p>
        <EChart
          v-else
          :option="lineOption"
          :theme="theme"
          height="210px"
          :label="`Spent this month so far: ${money(mtd.current.at(-1) ?? 0)}. Last month by the same day: ${money(mtd.previous[mtd.current.length - 1] ?? 0)}.${budgetLine == null ? '' : ` Monthly budget: ${money(budgetLine)}.`}`"
        />
      </CardContent>
    </Card>
    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-2">
        <div class="space-y-1.5">
          <CardTitle class="text-base">Spending by category</CardTitle>
          <CardDescription>This month, largest first.</CardDescription>
        </div>
        <RouterLink to="/reports" class="text-muted-foreground flex items-center gap-1 text-sm underline-offset-4 hover:underline">
          Reports <ArrowRightIcon class="size-4" aria-hidden="true" />
        </RouterLink>
      </CardHeader>
      <CardContent>
        <Skeleton v-if="loading" class="h-52 w-full" />
        <p v-else-if="error" class="text-destructive text-sm">{{ error }}</p>
        <p v-else-if="!slices.length" class="text-muted-foreground py-10 text-center text-sm">Nothing spent this month yet.</p>
        <EChart v-else :option="pieOption" :theme="theme" height="210px" :label="`Spending by category: ${slices.map((s) => `${s.name} ${money(s.value)}`).join(', ')}.`" />
      </CardContent>
    </Card>
  </div>
</template>
