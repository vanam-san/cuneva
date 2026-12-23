<script setup lang="ts">
import { ChartNetworkIcon, CircleAlertIcon, InfoIcon, TriangleAlertIcon } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import CatalogueChart from '@/components/charts/CatalogueChart.vue'
import { BUDGET_MONTHS } from '@/components/charts/chartViews'
import AddToDashboard from '@/components/dashboard/AddToDashboard.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import { useChartContext } from '@/composables/useChartContext'
import { CHARTS } from '@/config/charts'
import { fillRows } from '@/lib/dashboards'
import { monthToDateStart, previousRange, totals } from '@/lib/insights'
import { periodRange, type PeriodId } from '@/lib/period'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type Insights, type MonthlyBudgetHistory } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

/**
 * Visualizations: the same money as Reports, drawn more ways. Everything is in the base
 * currency at the rate in effect on each date, for one period and all accounts or one.
 */
type Range = Exclude<PeriodId, 'month'> | 'custom'

const api = ledgerBackend()
const ledger = useLedgerStore()
const preview = api.kind === 'preview'

const range = ref<Range>('6m')
const from = ref('')
const to = ref(todayIso())
const account = ref('')
const compare = ref(false)
const detail = ref(false)
const data = ref<Insights | null>(null)
const before = ref<Insights | null>(null)
const recent = ref<Insights | null>(null)
/** The monthly budget (D27) over the last 12 months, whatever the period chosen. */
const budgetHistory = ref<MonthlyBudgetHistory | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)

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
    const accountIds = account.value ? [account.value] : undefined
    const today = todayIso()
    const prior = previousRange(from.value, to.value)
    const [now, last, month, history] = await Promise.all([
      api.insightsRun({ from: from.value, to: to.value, accountIds }),
      compare.value ? api.insightsRun({ ...prior, accountIds }) : Promise.resolve(null),
      api.insightsRun({ from: monthToDateStart(today), to: today, accountIds }),
      api.budgetMonthlyHistory(today.slice(0, 7), BUDGET_MONTHS),
    ])
    if (mine !== ticket) return
    data.value = now
    before.value = last
    recent.value = month
    budgetHistory.value = history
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
watch([account, compare], () => void load())
watch(() => ledger.revision, () => void load())

const context = useChartContext(() => ({
  insights: data.value,
  recent: recent.value,
  budget: budgetHistory.value,
  report: null,
  from: from.value,
  to: to.value,
  account: account.value,
  detail: detail.value,
}))
const money = (minor: number) => formatMoney(minor, data.value?.currency ?? ledger.baseCurrency, data.value?.decimals ?? 2)
const busy = computed(() => loading.value || !data.value)

const charts = CHARTS.filter((c) => c.group === 'visualizations')
const fullWidth = fillRows(charts.map((c) => c.wide))

const tiles = computed(() => {
  const now = data.value ? totals(data.value) : { income: 0, spent: 0, balance: 0 }
  const was = before.value ? totals(before.value) : null
  return [
    { label: 'Income', value: now.income, was: was?.income ?? null },
    { label: 'Spent', value: now.spent, was: was?.spent ?? null },
    { label: now.balance < 0 ? 'Overspent' : 'Left over', value: Math.abs(now.balance), was: was ? Math.abs(was.balance) : null },
  ]
})
</script>

<template>
  <div class="w-full space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Visualizations" description="Where your money flowed, when, and with whom." :icon="ChartNetworkIcon" />

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <div class="flex flex-wrap items-end gap-3">
      <div class="space-y-1">
        <Label for="viz-range">Period</Label>
        <NativeSelect id="viz-range" v-model="range" class="w-44">
          <NativeSelectOption value="3m">Last 3 months</NativeSelectOption>
          <NativeSelectOption value="6m">Last 6 months</NativeSelectOption>
          <NativeSelectOption value="12m">Last 12 months</NativeSelectOption>
          <NativeSelectOption value="ytd">This year</NativeSelectOption>
          <NativeSelectOption value="custom">Choose dates</NativeSelectOption>
        </NativeSelect>
      </div>
      <template v-if="range === 'custom'">
        <div class="space-y-1">
          <Label for="viz-from">From</Label>
          <Input id="viz-from" v-model="from" type="date" class="w-40" />
        </div>
        <div class="space-y-1">
          <Label for="viz-to">To</Label>
          <Input id="viz-to" v-model="to" type="date" class="w-40" />
        </div>
      </template>
      <div class="space-y-1">
        <Label for="viz-account">Accounts</Label>
        <NativeSelect id="viz-account" v-model="account" class="w-48">
          <NativeSelectOption value="">All accounts</NativeSelectOption>
          <NativeSelectOption v-for="a in ledger.accounts" :key="a.id" :value="a.id">{{ a.name }}</NativeSelectOption>
        </NativeSelect>
      </div>
      <div class="flex h-9 items-center gap-2">
        <Switch id="viz-compare" v-model="compare" />
        <Label for="viz-compare">Compare with the period before</Label>
      </div>
    </div>

    <Alert v-if="error" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>The charts could not be made</AlertTitle>
      <AlertDescription class="flex flex-wrap items-center gap-2">{{ error }} <Button size="sm" variant="outline" @click="load">Try again</Button></AlertDescription>
    </Alert>

    <template v-else>
      <div class="grid grid-cols-3 gap-3">
        <Card v-for="s in tiles" :key="s.label" class="gap-0 py-0">
          <CardContent class="p-3 sm:p-4">
            <p class="text-muted-foreground text-xs sm:text-sm">{{ s.label }}</p>
            <Skeleton v-if="busy" class="mt-1 h-6 w-20" />
            <template v-else>
              <p class="truncate text-base font-semibold tabular-nums sm:text-xl" :title="money(s.value)">{{ money(s.value) }}</p>
              <p v-if="s.was !== null" class="text-muted-foreground truncate text-xs tabular-nums" :title="`Period before: ${money(s.was)}`">
                Before: {{ money(s.was) }}
              </p>
            </template>
          </CardContent>
        </Card>
      </div>

      <Alert v-if="data?.missingRates">
        <TriangleAlertIcon aria-hidden="true" />
        <AlertTitle>{{ data.missingRates }} amount{{ data.missingRates === 1 ? ' has' : 's have' }} no exchange rate</AlertTitle>
        <AlertDescription class="flex flex-wrap items-center gap-2">
          {{ data.missingCurrencies.join(', ') }} amounts with no rate on or before their date are left out of these charts.
          <RouterLink to="/settings/currency" class="underline underline-offset-4">Add a rate</RouterLink>
        </AlertDescription>
      </Alert>

      <div class="grid gap-6 md:grid-cols-2">
        <CatalogueChart
          v-for="(c, i) in charts"
          :key="c.id"
          :chart="c.id"
          :context="context"
          :loading="busy"
          :class="fullWidth[i] ? 'md:col-span-2' : ''"
        >
          <template #actions><AddToDashboard :chart="c.id" :period="range === 'custom' ? undefined : range" :account="account" :detail="detail" /></template>
          <div v-if="c.id === 'flow'" class="mt-3 flex items-center gap-2 px-2 sm:px-0">
            <Switch id="viz-detail" v-model="detail" />
            <Label for="viz-detail">Show categories instead of groups</Label>
          </div>
        </CatalogueChart>
      </div>
    </template>
  </div>
</template>
