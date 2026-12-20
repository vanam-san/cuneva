<script setup lang="ts">
import { ChartNetworkIcon, CircleAlertIcon, InfoIcon, TriangleAlertIcon } from '@lucide/vue'
import type { EChartsOption } from 'echarts'
import { SankeyChart } from 'echarts/charts'
import { use } from 'echarts/core'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import ChartCard from '@/components/charts/ChartCard.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import { useChartTheme } from '@/composables/useChartTheme'
import { cssVarColor } from '@/lib/cssColor'
import { toCsv } from '@/lib/export'
import {
  EVERYTHING_ELSE,
  WEEKDAYS,
  foldTop,
  monthToDate,
  monthToDateStart,
  monthlyBudgetSeries,
  previousRange,
  sankey,
  spendingTree,
  totals,
  weekdayAverages,
  type CategoryLookup,
} from '@/lib/insights'
import { compactIndian, formatMinor } from '@/lib/money'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type Insights, type MonthlyBudgetHistory } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

// Only this page draws a Sankey diagram, so its code stays in this page's chunk.
use([SankeyChart])

/**
 * Visualizations: the same money as Reports, drawn more ways. Everything is in the base
 * currency at the rate in effect on each date, for one period and all accounts or one.
 */
type Range = '3m' | '6m' | '12m' | 'ytd' | 'custom'

const api = ledgerBackend()
const ledger = useLedgerStore()
const preview = api.kind === 'preview'
const theme = useChartTheme()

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
const BUDGET_MONTHS = 12
const loading = ref(true)
const error = ref<string | null>(null)

function monthsBack(n: number): string {
  const [y, m] = todayIso().split('-').map(Number) as [number, number]
  return new Date(Date.UTC(y, m - n, 1)).toISOString().slice(0, 10)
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

const cur = computed(() => data.value?.currency ?? ledger.baseCurrency)
const dec = computed(() => data.value?.decimals ?? 2)
const money = (minor: number) => formatMoney(minor, cur.value, dec.value)
const plain = (minor: number) => formatMinor(minor, dec.value)
const axisLabel = (minor: number) => (cur.value === 'INR' ? compactIndian(minor, dec.value) : formatMinor(Math.round(minor), dec.value))
const tooltipMoney = (v: unknown) => money(Number(v))
const valueAxis = computed(() => ({ type: 'value' as const, axisLabel: { formatter: (v: number) => axisLabel(v) } }))
const lookup: CategoryLookup = (id) => {
  const c = id ? ledger.categoryById.get(id) : undefined
  return c ? { name: c.name, groupName: c.groupName } : undefined
}
const categoryName = (id: string | null) => (id ? (lookup(id)?.name ?? 'Deleted category') : 'No category')
const accountName = (id: string) => ledger.accountById.get(id)?.name ?? 'Deleted account'
const monthName = (m: string) => new Intl.DateTimeFormat('en-IN', { month: 'short', year: '2-digit', timeZone: 'UTC' }).format(new Date(`${m}-01T00:00:00Z`))
const stem = (name: string) => `cuneva-${name}-${from.value}-to-${to.value}`
const csvAmount = computed(() => `(${cur.value})`)
const busy = computed(() => loading.value || !data.value)

// ---------------------------------------------------------------------- summary tiles

const tiles = computed(() => {
  const now = data.value ? totals(data.value) : { income: 0, spent: 0, balance: 0 }
  const was = before.value ? totals(before.value) : null
  return [
    { label: 'Income', value: now.income, was: was?.income ?? null },
    { label: 'Spent', value: now.spent, was: was?.spent ?? null },
    { label: now.balance < 0 ? 'Overspent' : 'Left over', value: Math.abs(now.balance), was: was ? Math.abs(was.balance) : null },
  ]
})

// ---------------------------------------------------------------------- 1. Sankey

const flow = computed(() => sankey(data.value?.income ?? [], data.value?.spending ?? [], lookup, detail.value))

const sankeyOption = computed<EChartsOption>(() => {
  const t = theme.value
  const danger = cssVarColor('--destructive', '#dc2626')
  // "Left over" keeps its own colour; spending cycles through the others.
  const spendingColors = t.palette.filter((_, i) => i !== 0 && i !== 2)
  let spendingIndex = 0
  const color = (role: string) => {
    if (role === 'source') return t.palette[0]
    if (role === 'middle') return t.muted
    if (role === 'left') return t.palette[2]
    if (role === 'short') return danger
    return spendingColors[spendingIndex++ % spendingColors.length]
  }
  // A sliver's label would overlap its neighbours: it keeps its tooltip instead.
  const f = flow.value
  const total = Math.max(f.income, f.spent, 1)
  const size = (name: string) =>
    Math.max(
      f.links.filter((l) => l.source === name).reduce((s, l) => s + l.value, 0),
      f.links.filter((l) => l.target === name).reduce((s, l) => s + l.value, 0),
    )
  return {
    tooltip: {
      trigger: 'item',
      formatter: (p: unknown) => {
        const q = p as { dataType?: string; name: string; value: number; data: { source?: string; target?: string } }
        return q.dataType === 'edge' ? `${q.data.source} → ${q.data.target}: ${money(q.value)}` : `${q.name}: ${money(q.value)}`
      },
    },
    series: [
      {
        type: 'sankey',
        left: 4,
        right: 96,
        top: 16,
        bottom: 16,
        nodeWidth: 12,
        nodeGap: 10,
        // Keep the order given: largest first, "Left over" last.
        layoutIterations: 0,
        draggable: false,
        emphasis: { focus: 'adjacency' },
        lineStyle: { color: 'gradient', opacity: 0.3, curveness: 0.5 },
        label: { color: t.text, fontSize: 11, formatter: (p: { name: string; value: unknown }) => `${p.name}\n${axisLabel(Number(p.value))}` },
        data: f.nodes.map((n) => ({
          name: n.name,
          itemStyle: { color: color(n.role) },
          ...(size(n.name) / total < 0.04 ? { label: { show: false } } : {}),
        })),
        links: f.links,
      },
    ],
  } as EChartsOption
})

const sankeyLabel = computed(() => {
  const f = flow.value
  const outs = f.links.filter((l) => l.source === 'Income').map((l) => `${l.target} ${money(l.value)}`)
  return `Where the money went: ${money(f.income)} in, ${money(f.spent)} spent. ${outs.join(', ')}.`
})

const sankeyCsv = () =>
  toCsv(flow.value.links, [
    { header: 'From', value: (l) => l.source },
    { header: 'To', value: (l) => l.target },
    { header: `Amount ${csvAmount.value}`, value: (l) => plain(l.value) },
  ])

// ---------------------------------------------------------------------- 2. Month to date

const mtd = computed(() => monthToDate(recent.value?.days ?? [], todayIso()))
const mtdEmpty = computed(() => !mtd.value.current.some(Boolean) && !mtd.value.previous.some(Boolean))

/** This month's monthly budget (amount + carried in), drawn as a line when one is set. It covers
 * every budget account, so it is left out while the charts show one account. */
const budgetThisMonth = computed(() => {
  if (account.value) return null
  const thisMonth = todayIso().slice(0, 7)
  return budgetHistory.value?.months.find((m) => m.month === thisMonth)?.available ?? null
})

const mtdOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'axis', valueFormatter: tooltipMoney },
  legend: { top: 0 },
  grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
  xAxis: { type: 'category', data: mtd.value.days.map(String), boundaryGap: false },
  yAxis: valueAxis.value,
  series: [
    { name: 'This month', type: 'line', data: mtd.value.current, showSymbol: false, lineStyle: { width: 2.5 }, color: theme.value.primary },
    { name: 'Last month', type: 'line', data: mtd.value.previous, showSymbol: false, lineStyle: { type: [8, 4] }, color: theme.value.palette[1] },
    { name: '3-month average', type: 'line', data: mtd.value.average, showSymbol: false, lineStyle: { type: 'dotted' }, color: theme.value.muted },
    ...(budgetThisMonth.value === null
      ? []
      : [
          {
            name: 'Monthly budget',
            type: 'line' as const,
            data: mtd.value.days.map(() => budgetThisMonth.value),
            showSymbol: false,
            lineStyle: { type: 'dashed' as const, width: 1.5 },
            color: cssVarColor('--destructive', '#dc2626'),
          },
        ]),
  ],
}))

const mtdLabel = computed(() => {
  const base = `Spent this month so far: ${money(mtd.value.current.at(-1) ?? 0)}. Last month by the same day: ${money(mtd.value.previous[mtd.value.current.length - 1] ?? 0)}.`
  return budgetThisMonth.value === null ? base : `${base} Monthly budget: ${money(budgetThisMonth.value)}.`
})

const mtdCsv = () =>
  toCsv(mtd.value.days, [
    { header: 'Day of month', value: (d) => String(d) },
    { header: `This month ${csvAmount.value}`, value: (d) => (d <= mtd.value.current.length ? plain(mtd.value.current[d - 1]!) : '') },
    { header: `Last month ${csvAmount.value}`, value: (d) => plain(mtd.value.previous[d - 1]!) },
    { header: `3-month average ${csvAmount.value}`, value: (d) => plain(mtd.value.average[d - 1]!) },
    ...(budgetThisMonth.value === null ? [] : [{ header: `Monthly budget ${csvAmount.value}`, value: () => plain(budgetThisMonth.value!) }]),
  ])

// ---------------------------------------------------------------------- 2b. Monthly budget

const budgetSeries = computed(() => monthlyBudgetSeries(budgetHistory.value?.months ?? [], todayIso().slice(0, 7), BUDGET_MONTHS))
const budgetOn = computed(() => !!budgetHistory.value?.months.length)

const budgetOption = computed<EChartsOption>(() => {
  const s = budgetSeries.value
  const danger = cssVarColor('--destructive', '#dc2626')
  return {
    tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => (v === null || v === undefined || v === '-' ? '—' : money(Number(v))) },
    legend: { top: 0 },
    grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
    xAxis: { type: 'category', data: s.months.map(monthName) },
    yAxis: valueAxis.value,
    series: [
      { name: 'Available', type: 'bar', data: s.available, color: theme.value.palette[0], barGap: '10%' },
      {
        name: 'Spent',
        type: 'bar',
        data: s.spent.map((v, i) => (v === null ? null : { value: v, itemStyle: s.over[i] ? { color: danger } : undefined })),
        color: theme.value.palette[1],
      },
      { name: 'Carried to next month', type: 'line', data: s.carriedOut, showSymbol: true, symbolSize: 5, color: theme.value.palette[2], connectNulls: false },
    ],
  } as EChartsOption
})

const budgetLabel = computed(() => {
  const months = budgetHistory.value?.months ?? []
  const over = months.filter((m) => m.left < 0).length
  const last = months.at(-1)
  return `Monthly budget, last ${BUDGET_MONTHS} months: ${months.length} month${months.length === 1 ? '' : 's'} with a budget, ${over} over.${last ? ` ${monthName(last.month)}: ${money(last.spent)} spent of ${money(last.available)}.` : ''}`
})

const budgetCsv = () =>
  toCsv(budgetHistory.value?.months ?? [], [
    { header: 'Month', value: (m) => m.month },
    { header: `Monthly amount ${csvAmount.value}`, value: (m) => plain(m.amount) },
    { header: `Carried in ${csvAmount.value}`, value: (m) => plain(m.carried) },
    { header: `Available ${csvAmount.value}`, value: (m) => plain(m.available) },
    { header: `Spent ${csvAmount.value}`, value: (m) => plain(m.spent) },
    { header: `Left ${csvAmount.value}`, value: (m) => plain(m.left) },
  ])

// ---------------------------------------------------------------------- 3. Treemap

const tree = computed(() => spendingTree(data.value?.spending ?? [], lookup))

const treeOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'item', valueFormatter: tooltipMoney },
  series: [
    {
      type: 'treemap',
      roam: false,
      nodeClick: 'zoomToNode',
      width: '100%',
      height: '88%',
      top: 0,
      breadcrumb: { show: true, bottom: 0, itemStyle: { color: theme.value.background, borderColor: theme.value.border, textStyle: { color: theme.value.text } } },
      label: { show: true, formatter: '{b}', fontSize: 11 },
      upperLabel: { show: true, height: 20, color: '#fff' },
      itemStyle: { borderColor: theme.value.background, borderWidth: 1, gapWidth: 1 },
      levels: [{ itemStyle: { borderWidth: 2, gapWidth: 2, borderColor: theme.value.background } }, { colorSaturation: [0.35, 0.6] }],
      data: tree.value,
    },
  ],
}))

const treeCsv = () =>
  toCsv(
    tree.value.flatMap((g) => g.children!.map((c) => ({ group: g.name, category: c.name, value: c.value }))),
    [
      { header: 'Group', value: (r) => r.group },
      { header: 'Category', value: (r) => r.category },
      { header: `Spent ${csvAmount.value}`, value: (r) => plain(r.value) },
    ],
  )

// ---------------------------------------------------------------------- 4. Calendar

/** At most the last 12 months, so the cells stay readable on a phone. */
const calendarRange = computed<[string, string]>(() => {
  const end = to.value
  const [y, m, d] = end.split('-').map(Number) as [number, number, number]
  const yearAgo = new Date(Date.UTC(y - 1, m - 1, d + 1)).toISOString().slice(0, 10)
  return [from.value > yearAgo ? from.value : yearAgo, end]
})

const calendarDays = computed(() => (data.value?.days ?? []).filter((d) => d.spent > 0 && d.date >= calendarRange.value[0]))

const calendarOption = computed<EChartsOption>(() => {
  const values = calendarDays.value.map((d) => d.spent).sort((a, b) => a - b)
  const high = values[Math.floor(values.length * 0.95)] ?? values.at(-1) ?? 1
  return {
    tooltip: { trigger: 'item', formatter: (p: unknown) => {
      const q = p as { value: [string, number] }
      return `${q.value[0]}: ${money(q.value[1])}`
    } },
    visualMap: { show: false, min: 0, max: Math.max(high, 1), inRange: { color: [theme.value.border, theme.value.primary] } },
    calendar: {
      range: calendarRange.value,
      cellSize: ['auto', 14],
      top: 24,
      left: 28,
      right: 8,
      splitLine: { show: false },
      itemStyle: { color: 'transparent', borderColor: theme.value.background, borderWidth: 2 },
      yearLabel: { show: false },
      dayLabel: { firstDay: 1, nameMap: ['S', 'M', 'T', 'W', 'T', 'F', 'S'], color: theme.value.muted, fontSize: 10 },
      monthLabel: { color: theme.value.muted, fontSize: 10 },
    },
    series: [{ type: 'heatmap', coordinateSystem: 'calendar', data: calendarDays.value.map((d) => [d.date, d.spent]) }],
  }
})

const calendarCsv = () =>
  toCsv(data.value?.days ?? [], [
    { header: 'Date', value: (d) => d.date },
    { header: `Income ${csvAmount.value}`, value: (d) => plain(d.income) },
    { header: `Spent ${csvAmount.value}`, value: (d) => plain(d.spent) },
  ])

// ---------------------------------------------------------------------- 5 and 6. Payees and tags

const topPayees = computed(() => foldTop((data.value?.payees ?? []).map((p) => ({ name: p.id ? p.name : 'No payee', value: p.amount })), 10))
const topTags = computed(() => foldTop((data.value?.tags ?? []).map((p) => ({ name: p.name, value: p.amount })), 10))

function barOption(list: { name: string; value: number }[]): EChartsOption {
  const rows = [...list].reverse()
  return {
    tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' }, valueFormatter: tooltipMoney },
    grid: { left: 8, right: 24, top: 8, bottom: 8, containLabel: true },
    xAxis: valueAxis.value,
    yAxis: { type: 'category', data: rows.map((r) => r.name), axisLabel: { width: 110, overflow: 'truncate' } },
    series: [
      {
        type: 'bar',
        barMaxWidth: 20,
        itemStyle: { borderRadius: [0, 4, 4, 0] },
        data: rows.map((r) => ({ value: r.value, itemStyle: { color: r.name === EVERYTHING_ELSE ? theme.value.muted : theme.value.primary } })),
      },
    ],
  }
}

const payeeCsv = () =>
  toCsv(data.value?.payees ?? [], [
    { header: 'Payee', value: (p) => (p.id ? p.name : 'No payee') },
    { header: `Spent ${csvAmount.value}`, value: (p) => plain(p.amount) },
  ])
const tagCsv = () =>
  toCsv(data.value?.tags ?? [], [
    { header: 'Tag', value: (p) => p.name },
    { header: `Spent ${csvAmount.value}`, value: (p) => plain(p.amount) },
  ])

const barHeight = (n: number) => `${Math.max(160, n * 30 + 40)}px`

// ---------------------------------------------------------------------- 7. Weekdays

const weekdays = computed(() => weekdayAverages(data.value?.days ?? [], from.value, to.value))

const weekdayOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' }, valueFormatter: tooltipMoney },
  grid: { left: 8, right: 16, top: 16, bottom: 8, containLabel: true },
  xAxis: { type: 'category', data: [...WEEKDAYS] },
  yAxis: valueAxis.value,
  series: [{ type: 'bar', barMaxWidth: 24, itemStyle: { borderRadius: [4, 4, 0, 0] }, color: theme.value.palette[1], data: weekdays.value }],
}))

const weekdayCsv = () =>
  toCsv([...WEEKDAYS], [
    { header: 'Weekday', value: (d) => d },
    { header: `Average spent ${csvAmount.value}`, value: (d) => plain(weekdays.value[WEEKDAYS.indexOf(d)]!) },
  ])

// ---------------------------------------------------------------------- 8. Income

const incomeSlices = computed(() =>
  foldTop((data.value?.income ?? []).map((i) => ({ name: i.categoryId ? categoryName(i.categoryId) : 'Other income', value: i.amount })), 6),
)

const incomeOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'item', valueFormatter: tooltipMoney },
  legend: { type: 'scroll', bottom: 0 },
  series: [
    {
      type: 'pie',
      radius: ['42%', '70%'],
      center: ['50%', '44%'],
      itemStyle: { borderColor: theme.value.background, borderWidth: 2 },
      label: { show: false },
      data: incomeSlices.value,
    },
  ],
}))

const incomeCsv = () =>
  toCsv(data.value?.income ?? [], [
    { header: 'Category', value: (i) => (i.categoryId ? categoryName(i.categoryId) : 'Other income') },
    { header: `Income ${csvAmount.value}`, value: (i) => plain(i.amount) },
  ])

// ---------------------------------------------------------------------- 9. Account balances

/** The six accounts with the largest balances at the end; the rest as "Other accounts". */
const balanceSeries = computed(() => {
  const list = (data.value?.accounts ?? []).filter((a) => a.balances.some(Boolean))
  const size = (a: { balances: number[] }) => Math.abs(a.balances.at(-1) ?? 0)
  const sorted = [...list].sort((a, b) => size(b) - size(a))
  const shown = sorted.slice(0, 6).map((a) => ({ name: accountName(a.accountId), balances: a.balances }))
  const rest = sorted.slice(6)
  if (rest.length) {
    shown.push({ name: 'Other accounts', balances: rest[0]!.balances.map((_, i) => rest.reduce((t, a) => t + a.balances[i]!, 0)) })
  }
  return shown
})

const balanceOption = computed<EChartsOption>(() => ({
  tooltip: { trigger: 'axis', valueFormatter: tooltipMoney },
  legend: { type: 'scroll', top: 0 },
  grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
  xAxis: { type: 'category', data: (data.value?.months ?? []).map(monthName) },
  yAxis: valueAxis.value,
  series: balanceSeries.value.map((s) => ({ name: s.name, type: 'bar', stack: 'balance', barMaxWidth: 28, data: s.balances })),
}))

const balanceCsv = () => {
  const months = data.value?.months ?? []
  return toCsv(data.value?.accounts ?? [], [
    { header: 'Account', value: (a) => accountName(a.accountId) },
    ...months.map((m, i) => ({ header: `${m} ${csvAmount.value}`, value: (a: { balances: number[] }) => plain(a.balances[i] ?? 0) })),
  ])
}

const noSpending = computed(() => !data.value?.spending.some((s) => s.amount > 0))
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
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

      <ChartCard
        title="Where the money went"
        :description="`Income on the left, spending ${detail ? 'by category' : 'by group'} and what was left on the right, in ${cur}.`"
        :option="sankeyOption"
        :theme="theme"
        :label="sankeyLabel"
        :file-stem="stem('flow')"
        :csv="sankeyCsv"
        :loading="busy"
        :empty="!flow.links.length"
        height="360px"
      >
        <div class="mt-3 flex items-center gap-2">
          <Switch id="viz-detail" v-model="detail" />
          <Label for="viz-detail">Show categories instead of groups</Label>
        </div>
      </ChartCard>

      <ChartCard
        title="This month so far"
        :description="budgetThisMonth === null ? 'Running total spent, against last month and the 3-month average.' : 'Running total spent, against last month, the 3-month average and your monthly budget.'"
        :option="mtdOption"
        :theme="theme"
        :label="mtdLabel"
        :file-stem="`cuneva-month-to-date-${todayIso()}`"
        :csv="mtdCsv"
        :loading="busy"
        :empty="mtdEmpty"
        empty-text="Nothing spent in the last four months."
        height="280px"
      />

      <ChartCard
        title="Monthly budget"
        description="The last 12 months: what each month had (its amount plus what was left before) and what was spent. A red bar went over; nothing is carried from it."
        :option="budgetOption"
        :theme="theme"
        :label="budgetLabel"
        :file-stem="`cuneva-monthly-budget-${todayIso().slice(0, 7)}`"
        :csv="budgetCsv"
        :loading="busy"
        :empty="!budgetOn"
        empty-text="No monthly budget in the last 12 months. Set one on the Budget page."
        height="280px"
      />

      <div class="grid gap-6 lg:grid-cols-2">
        <ChartCard
          title="Spending by group"
          description="Each box is a category; tap a group to zoom in."
          :option="treeOption"
          :theme="theme"
          :label="`Spending by group: ${tree.map((g) => `${g.name} ${money(g.value)}`).join(', ')}.`"
          :file-stem="stem('groups')"
          :csv="treeCsv"
          :loading="busy"
          :empty="noSpending"
        />
        <ChartCard
          title="Daily spending"
          :description="`Darker days cost more${calendarRange[0] !== from ? '; the last 12 months' : ''}.`"
          :option="calendarOption"
          :theme="theme"
          :label="`Daily spending calendar with ${calendarDays.length} days of spending.`"
          :file-stem="stem('daily')"
          :csv="calendarCsv"
          :loading="busy"
          :empty="!calendarDays.length"
          height="180px"
        />
        <ChartCard
          title="Top payees"
          description="Who you paid most; the rest grouped together."
          :option="barOption(topPayees)"
          :theme="theme"
          :label="`Top payees: ${topPayees.map((p) => `${p.name} ${money(p.value)}`).join(', ')}.`"
          :file-stem="stem('payees')"
          :csv="payeeCsv"
          :loading="busy"
          :empty="!topPayees.length"
          :height="barHeight(topPayees.length)"
        />
        <ChartCard
          title="Spending by tag"
          description="A transaction with two tags counts under both."
          :option="barOption(topTags)"
          :theme="theme"
          :label="`Spending by tag: ${topTags.map((p) => `${p.name} ${money(p.value)}`).join(', ')}.`"
          :file-stem="stem('tags')"
          :csv="tagCsv"
          :loading="busy"
          :empty="!topTags.length"
          empty-text="No tagged spending in this period."
          :height="barHeight(topTags.length)"
        />
        <ChartCard
          title="Spending by weekday"
          description="Average spent on each day of the week."
          :option="weekdayOption"
          :theme="theme"
          :label="`Average spending by weekday: ${WEEKDAYS.map((d, i) => `${d} ${money(weekdays[i] ?? 0)}`).join(', ')}.`"
          :file-stem="stem('weekdays')"
          :csv="weekdayCsv"
          :loading="busy"
          :empty="noSpending"
          height="240px"
        />
        <ChartCard
          title="Income sources"
          description="Money in by income category."
          :option="incomeOption"
          :theme="theme"
          :label="`Income sources: ${incomeSlices.map((p) => `${p.name} ${money(p.value)}`).join(', ')}.`"
          :file-stem="stem('income')"
          :csv="incomeCsv"
          :loading="busy"
          :empty="!incomeSlices.length"
          empty-text="No income in this period."
          height="280px"
        />
      </div>

      <ChartCard
        title="Account balances"
        description="Each account's balance at the end of every month; debts below zero."
        :option="balanceOption"
        :theme="theme"
        :label="`Account balances at the end of each month for ${balanceSeries.length} accounts.`"
        :file-stem="stem('balances')"
        :csv="balanceCsv"
        :loading="busy"
        :empty="!balanceSeries.length"
        height="320px"
      />
    </template>
  </div>
</template>
