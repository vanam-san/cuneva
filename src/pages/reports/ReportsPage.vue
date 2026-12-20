<script setup lang="ts">
import { BarChart3Icon, CircleAlertIcon, DownloadIcon, FileSpreadsheetIcon, ImageIcon, InfoIcon, TriangleAlertIcon } from '@lucide/vue'
import type { EChartsOption } from 'echarts'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { toast } from 'vue-sonner'
import EChart from '@/components/charts/EChart.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useChartTheme } from '@/composables/useChartTheme'
import { toCsv, downloadText } from '@/lib/export'
import { compactIndian, formatMinor } from '@/lib/money'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { exportReportXlsx } from '@/services/statements'
import { ledgerBackend, PREVIEW_NOTICE, type Report } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

/**
 * Reports (Phase 7): spending by category, income against expense, cash flow, net worth and
 * category trends, all in the base currency at the rate in effect on each date. Charts export
 * as PNG and the figures behind them as CSV, or as Excel in the Android app (Phase 8).
 */
type View = 'spending' | 'flow' | 'cash' | 'worth' | 'trends'
const VIEWS: { id: View; label: string }[] = [
  { id: 'spending', label: 'Spending' },
  { id: 'flow', label: 'Income vs expense' },
  { id: 'cash', label: 'Cash flow' },
  { id: 'worth', label: 'Net worth' },
  { id: 'trends', label: 'Trends' },
]
type Range = '3m' | '6m' | '12m' | 'ytd' | 'custom'

const api = ledgerBackend()
const ledger = useLedgerStore()
const preview = api.kind === 'preview'
const theme = useChartTheme()

const view = ref<View>('spending')
const range = ref<Range>('6m')
const from = ref('')
const to = ref(todayIso())
const report = ref<Report | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)
const chart = ref<InstanceType<typeof EChart>>()

function monthsBack(n: number): string {
  const [y, m] = todayIso().split('-').map(Number) as [number, number]
  const d = new Date(Date.UTC(y, m - n, 1))
  return d.toISOString().slice(0, 10)
}

function applyRange() {
  if (range.value === 'custom') return
  to.value = todayIso()
  from.value = range.value === 'ytd' ? `${todayIso().slice(0, 4)}-01-01` : monthsBack(Number.parseInt(range.value, 10))
}
applyRange()

let ticket = 0
async function load() {
  if (!from.value || !to.value) return
  const mine = ++ticket
  loading.value = true
  error.value = null
  try {
    await ledger.load()
    const r = await api.reportRun({ from: from.value, to: to.value })
    if (mine === ticket) report.value = r
  } catch (e) {
    if (mine === ticket) error.value = errorMessage(e)
  } finally {
    if (mine === ticket) loading.value = false
  }
}

onMounted(load)
watch(range, () => {
  applyRange()
  void load()
})
watch([from, to], () => {
  if (range.value === 'custom') void load()
})
watch(() => ledger.revision, () => void load())

const cur = computed(() => report.value?.currency ?? ledger.baseCurrency)
const dec = computed(() => report.value?.decimals ?? 2)
const money = (minor: number) => formatMoney(minor, cur.value, dec.value)
const axisLabel = (minor: number) => (cur.value === 'INR' ? compactIndian(minor, dec.value) : formatMinor(Math.round(minor), dec.value))
const categoryName = (id: string | null) => (id ? (ledger.categoryById.get(id)?.name ?? 'Deleted category') : 'No category')
const monthName = (m: string) => new Intl.DateTimeFormat('en-IN', { month: 'short', year: '2-digit', timeZone: 'UTC' }).format(new Date(`${m}-01T00:00:00Z`))

/** Amounts stay in minor units; only the labels are formatted. */
const valueAxis = computed(() => ({ type: 'value' as const, axisLabel: { formatter: (v: number) => axisLabel(v) } }))
const tooltipMoney = (v: unknown) => money(Number(v))

const topSpending = computed(() => {
  const list = report.value?.spending ?? []
  if (list.length <= 8) return list.map((s) => ({ name: categoryName(s.categoryId), value: s.amount }))
  const top = list.slice(0, 7).map((s) => ({ name: categoryName(s.categoryId), value: s.amount }))
  return [...top, { name: 'Everything else', value: list.slice(7).reduce((sum, s) => sum + s.amount, 0) }]
})

const trendCategories = computed(() => (report.value?.spending ?? []).slice(0, 5).map((s) => s.categoryId))

const option = computed<EChartsOption>(() => {
  const r = report.value
  if (!r) return {}
  const months = r.months.map((m) => monthName(m.month))
  const grid = { left: 8, right: 16, top: 40, bottom: 8, containLabel: true }
  switch (view.value) {
    case 'spending':
      return {
        tooltip: { trigger: 'item', valueFormatter: tooltipMoney },
        legend: { type: 'scroll', bottom: 0 },
        series: [
          {
            type: 'pie',
            radius: ['40%', '70%'],
            center: ['50%', '45%'],
            itemStyle: { borderColor: theme.value.background, borderWidth: 2 },
            label: { show: false },
            data: topSpending.value,
          },
        ],
      }
    case 'flow':
      return {
        tooltip: { trigger: 'axis', valueFormatter: tooltipMoney },
        legend: { top: 0 },
        grid,
        xAxis: { type: 'category', data: months },
        yAxis: valueAxis.value,
        series: [
          { name: 'Income', type: 'bar', data: r.months.map((m) => m.income), itemStyle: { color: theme.value.palette[1] } },
          { name: 'Expense', type: 'bar', data: r.months.map((m) => -m.expense), itemStyle: { color: theme.value.palette[4] } },
        ],
      }
    case 'cash': {
      let running = 0
      return {
        tooltip: { trigger: 'axis', valueFormatter: tooltipMoney },
        legend: { top: 0 },
        grid,
        xAxis: { type: 'category', data: months },
        yAxis: valueAxis.value,
        series: [
          { name: 'Net for the month', type: 'bar', data: r.months.map((m) => ({ value: m.net, itemStyle: { color: m.net < 0 ? theme.value.palette[4] : theme.value.palette[1] } })) },
          { name: 'Running total', type: 'line', smooth: true, data: r.months.map((m) => (running += m.net)), itemStyle: { color: theme.value.primary } },
        ],
      }
    }
    case 'worth':
      return {
        tooltip: { trigger: 'axis', valueFormatter: tooltipMoney },
        legend: { top: 0 },
        grid,
        xAxis: { type: 'category', data: r.netWorth.map((p) => monthName(p.date.slice(0, 7))) },
        yAxis: valueAxis.value,
        series: [
          { name: 'Assets', type: 'bar', stack: 'worth', data: r.netWorth.map((p) => p.assets), itemStyle: { color: theme.value.palette[1] } },
          { name: 'Debts', type: 'bar', stack: 'worth', data: r.netWorth.map((p) => p.liabilities), itemStyle: { color: theme.value.palette[4] } },
          { name: 'Net worth', type: 'line', data: r.netWorth.map((p) => p.net), itemStyle: { color: theme.value.primary } },
        ],
      }
    case 'trends':
      return {
        tooltip: { trigger: 'axis', valueFormatter: tooltipMoney },
        legend: { type: 'scroll', top: 0 },
        grid,
        xAxis: { type: 'category', data: months },
        yAxis: valueAxis.value,
        series: trendCategories.value.map((id) => ({
          name: categoryName(id),
          type: 'line',
          smooth: true,
          data: r.months.map((m) => r.trends.find((t) => t.month === m.month && t.categoryId === id)?.amount ?? 0),
        })),
      }
  }
  return {}
})

const empty = computed(() => {
  const r = report.value
  if (!r) return false
  if (view.value === 'spending' || view.value === 'trends') return !r.spending.length
  if (view.value === 'worth') return r.netWorth.every((p) => p.assets === 0 && p.liabilities === 0)
  return r.months.every((m) => m.income === 0 && m.expense === 0)
})

const totals = computed(() => {
  const r = report.value
  return [
    { label: 'Income', value: r?.income ?? 0 },
    { label: 'Expense', value: r?.expense ?? 0 },
    { label: 'Net', value: (r?.income ?? 0) + (r?.expense ?? 0) },
  ]
})

const viewLabel = computed(() => VIEWS.find((v) => v.id === view.value)!.label)
const fileStem = computed(() => `cuneva-${view.value}-${from.value}-to-${to.value}`)

function exportPng() {
  chart.value?.exportPng(fileStem.value)
}

const savingXlsx = ref(false)

/** The view on screen as an Excel workbook, written by Rust to the place the user picks. */
async function exportXlsx() {
  if (!report.value || preview) return
  savingXlsx.value = true
  try {
    const rows = await exportReportXlsx(view.value, { from: from.value, to: to.value }, fileStem.value)
    if (rows !== null) toast.success('Excel file saved', { description: `${viewLabel.value}: ${rows} row${rows === 1 ? '' : 's'}` })
  } catch (e) {
    toast.error('Could not save the Excel file', { description: errorMessage(e) })
  } finally {
    savingXlsx.value = false
  }
}

async function exportCsv() {
  const r = report.value
  if (!r) return
  const amount = (minor: number) => formatMinor(minor, r.decimals)
  let csv: string
  if (view.value === 'spending') {
    csv = toCsv(r.spending, [
      { header: 'Category', value: (s) => categoryName(s.categoryId) },
      { header: `Spent (${r.currency})`, value: (s) => amount(s.amount) },
    ])
  } else if (view.value === 'worth') {
    csv = toCsv(r.netWorth, [
      { header: 'Date', value: (p) => p.date },
      { header: `Assets (${r.currency})`, value: (p) => amount(p.assets) },
      { header: `Debts (${r.currency})`, value: (p) => amount(p.liabilities) },
      { header: `Net worth (${r.currency})`, value: (p) => amount(p.net) },
    ])
  } else if (view.value === 'trends') {
    csv = toCsv(r.trends, [
      { header: 'Month', value: (t) => t.month },
      { header: 'Category', value: (t) => categoryName(t.categoryId) },
      { header: `Spent (${r.currency})`, value: (t) => amount(t.amount) },
    ])
  } else {
    csv = toCsv(r.months, [
      { header: 'Month', value: (m) => m.month },
      { header: `Income (${r.currency})`, value: (m) => amount(m.income) },
      { header: `Expense (${r.currency})`, value: (m) => amount(m.expense) },
      { header: `Net (${r.currency})`, value: (m) => amount(m.net) },
    ])
  }
  try {
    const saved = await downloadText(`${fileStem.value}.csv`, csv, 'text/csv;charset=utf-8')
    if (saved) toast.success('CSV saved', { description: saved })
  } catch (e) {
    toast.error('Could not save the CSV', { description: errorMessage(e) })
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Reports" description="Where the money went, and how your net worth is moving." :icon="BarChart3Icon" />

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <div class="flex flex-wrap items-end gap-3">
      <div class="space-y-1">
        <Label for="report-range">Period</Label>
        <NativeSelect id="report-range" v-model="range" class="w-44">
          <NativeSelectOption value="3m">Last 3 months</NativeSelectOption>
          <NativeSelectOption value="6m">Last 6 months</NativeSelectOption>
          <NativeSelectOption value="12m">Last 12 months</NativeSelectOption>
          <NativeSelectOption value="ytd">This year</NativeSelectOption>
          <NativeSelectOption value="custom">Choose dates</NativeSelectOption>
        </NativeSelect>
      </div>
      <template v-if="range === 'custom'">
        <div class="space-y-1">
          <Label for="report-from">From</Label>
          <Input id="report-from" v-model="from" type="date" class="w-40" />
        </div>
        <div class="space-y-1">
          <Label for="report-to">To</Label>
          <Input id="report-to" v-model="to" type="date" class="w-40" />
        </div>
      </template>
    </div>

    <Alert v-if="error" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>The report could not be made</AlertTitle>
      <AlertDescription class="flex flex-wrap items-center gap-2">{{ error }} <Button size="sm" variant="outline" @click="load">Try again</Button></AlertDescription>
    </Alert>

    <template v-else>
      <div class="grid grid-cols-3 gap-3">
        <Card v-for="s in totals" :key="s.label" class="gap-0 py-0">
          <CardContent class="p-3 sm:p-4">
            <p class="text-muted-foreground text-xs sm:text-sm">{{ s.label }}</p>
            <Skeleton v-if="loading" class="mt-1 h-6 w-20" />
            <p v-else class="truncate text-base font-semibold tabular-nums sm:text-xl" :title="money(s.value)">{{ money(s.value) }}</p>
          </CardContent>
        </Card>
      </div>

      <Alert v-if="report?.missingRates">
        <TriangleAlertIcon aria-hidden="true" />
        <AlertTitle>{{ report.missingRates }} amount{{ report.missingRates === 1 ? ' has' : 's have' }} no exchange rate</AlertTitle>
        <AlertDescription class="flex flex-wrap items-center gap-2">
          {{ report.missingCurrencies.join(', ') }} amounts with no rate on or before their date are left out of these totals.
          <RouterLink to="/settings/currency" class="underline underline-offset-4">Add a rate</RouterLink>
        </AlertDescription>
      </Alert>

      <Card>
        <CardHeader class="space-y-3">
          <Tabs v-model="view">
            <TabsList class="h-auto w-full flex-wrap justify-start">
              <TabsTrigger v-for="v in VIEWS" :key="v.id" :value="v.id">{{ v.label }}</TabsTrigger>
            </TabsList>
          </Tabs>
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle class="text-base">{{ viewLabel }}</CardTitle>
              <CardDescription>In {{ cur }}, at the rate in effect on each date.</CardDescription>
            </div>
            <div class="flex gap-2">
              <Button variant="outline" size="sm" :disabled="loading || empty" @click="exportPng"><ImageIcon aria-hidden="true" /> PNG</Button>
              <Button variant="outline" size="sm" :disabled="loading || !report" @click="exportCsv"><DownloadIcon aria-hidden="true" /> CSV</Button>
              <Button
                variant="outline"
                size="sm"
                :disabled="loading || !report || preview || savingXlsx"
                :title="preview ? 'Excel export needs the Android app' : undefined"
                @click="exportXlsx"
              >
                <FileSpreadsheetIcon aria-hidden="true" /> Excel
              </Button>
            </div>
          </div>
        </CardHeader>
        <CardContent>
          <Skeleton v-if="loading" class="h-80 w-full" />
          <p v-else-if="empty" class="text-muted-foreground py-16 text-center text-sm">Nothing to show for this period.</p>
          <EChart v-else ref="chart" :option="option" :theme="theme" height="340px" :label="`${viewLabel}, ${from} to ${to}`" />

          <ol v-if="!loading && !empty && view === 'spending'" class="mt-4 divide-y text-sm">
            <li v-for="s in report!.spending" :key="s.categoryId ?? 'none'" class="flex justify-between gap-2 py-2">
              <span class="truncate">{{ categoryName(s.categoryId) }}</span><span class="tabular-nums">{{ money(s.amount) }}</span>
            </li>
          </ol>
        </CardContent>
      </Card>
    </template>
  </div>
</template>
