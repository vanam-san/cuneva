<script setup lang="ts">
import { BarChart3Icon, CircleAlertIcon, DownloadIcon, FileSpreadsheetIcon, ImageIcon, InfoIcon, TriangleAlertIcon } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { toast } from 'vue-sonner'
import EChart from '@/components/charts/EChart.vue'
import { chartView } from '@/components/charts/chartViews'
import AddToDashboard from '@/components/dashboard/AddToDashboard.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useChartContext } from '@/composables/useChartContext'
import type { ChartId } from '@/config/charts'
import { downloadText } from '@/lib/export'
import { periodRange, type PeriodId } from '@/lib/period'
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
type Range = Exclude<PeriodId, 'month'> | 'custom'

const api = ledgerBackend()
const ledger = useLedgerStore()
const preview = api.kind === 'preview'

const view = ref<View>('spending')
const range = ref<Range>('6m')
const from = ref('')
const to = ref(todayIso())
const report = ref<Report | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)
const chart = ref<InstanceType<typeof EChart>>()

function applyRange() {
  if (range.value === 'custom') return
  const r = periodRange(range.value)
  from.value = r.from
  to.value = r.to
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
const categoryName = (id: string | null) => (id ? (ledger.categoryById.get(id)?.name ?? 'Deleted category') : 'No category')

const context = useChartContext(() => ({ insights: null, recent: null, budget: null, report: report.value, from: from.value, to: to.value, account: '', detail: false }))
const chartId = computed<ChartId>(() => `report-${view.value}`)
const drawn = computed(() => chartView(chartId.value, context.value))
const empty = computed(() => !!report.value && drawn.value.empty)

const totals = computed(() => {
  const r = report.value
  return [
    { label: 'Income', value: r?.income ?? 0 },
    { label: 'Expense', value: r?.expense ?? 0 },
    { label: 'Net', value: (r?.income ?? 0) + (r?.expense ?? 0) },
  ]
})

const viewLabel = computed(() => VIEWS.find((v) => v.id === view.value)!.label)
const fileStem = computed(() => drawn.value.fileStem)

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
  if (!report.value) return
  try {
    const saved = await downloadText(`${fileStem.value}.csv`, drawn.value.csv(), 'text/csv;charset=utf-8')
    if (saved) toast.success('CSV saved', { description: saved })
  } catch (e) {
    toast.error('Could not save the CSV', { description: errorMessage(e) })
  }
}
</script>

<template>
  <div class="w-full space-y-6 p-4 sm:p-6 lg:p-8">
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

      <Card class="-mx-4 rounded-none border-x-0 sm:mx-0 sm:rounded-xl sm:border-x">
        <CardHeader class="space-y-3 px-4 sm:px-6">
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
            <div class="flex flex-wrap gap-2">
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
              <AddToDashboard :chart="chartId" :period="range === 'custom' ? undefined : range" />
            </div>
          </div>
        </CardHeader>
        <CardContent class="px-2 sm:px-6">
          <Skeleton v-if="loading" class="h-80 w-full" />
          <p v-else-if="empty" class="text-muted-foreground py-16 text-center text-sm">Nothing to show for this period.</p>
          <EChart v-else ref="chart" :option="drawn.option" :theme="context.theme" :height="drawn.height" :label="drawn.label" />

          <ol v-if="!loading && !empty && view === 'spending'" class="mt-4 divide-y px-2 text-sm sm:px-0">
            <li v-for="s in report!.spending" :key="s.categoryId ?? 'none'" class="flex justify-between gap-2 py-2">
              <span class="truncate">{{ categoryName(s.categoryId) }}</span><span class="tabular-nums">{{ money(s.amount) }}</span>
            </li>
          </ol>
        </CardContent>
      </Card>
    </template>
  </div>
</template>
