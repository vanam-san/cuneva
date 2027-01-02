import type { EChartsOption } from 'echarts'
import { SankeyChart } from 'echarts/charts'
import { use } from 'echarts/core'
import type { ChartId } from '@/config/charts'
import type { ChartTheme } from '@/composables/useChartTheme'
import { cssVarColor } from '@/lib/cssColor'
import { toCsv } from '@/lib/export'
import {
  EVERYTHING_ELSE,
  MIDDLE,
  WEEKDAYS,
  foldTop,
  monthToDate,
  monthlyBudgetSeries,
  sankey,
  spendingTree,
  weekdayAverages,
  type CategoryLookup,
  type Slice,
} from '@/lib/insights'
import { compactIndian, formatMinor } from '@/lib/money'
import type { Insights, MonthlyBudgetHistory, Report } from '@/services/ledger'

// Only the flow chart draws a Sankey diagram, so its code stays out of the shared chart setup.
use([SankeyChart])

/** What a chart is drawn from. A chart uses the one source named in `config/charts.ts`. */
export interface ChartData {
  /** The period and account chosen. */
  insights: Insights | null
  /** The last four months, for the running total. */
  recent: Insights | null
  /** The monthly budget (D27) over the last 12 months, whatever the period chosen. */
  budget: MonthlyBudgetHistory | null
  report: Report | null
}

export interface ChartContext extends ChartData {
  theme: ChartTheme
  from: string
  to: string
  today: string
  baseCurrency: string
  /** One account, or empty for all of them. */
  account: string
  /** The flow chart by category instead of by group. */
  detail: boolean
  category: CategoryLookup
  accountName: (id: string) => string
  formatMoney: (minor: number, currency: string, decimals: number) => string
}

export interface ChartView {
  description: string
  option: EChartsOption
  /** Read aloud in place of the chart. */
  label: string
  fileStem: string
  csv: () => string
  empty: boolean
  emptyText?: string
  height?: string
}

export const BUDGET_MONTHS = 12

type Row = Record<string, unknown>
type Builder = (c: ChartContext, h: Helpers) => ChartView

/** Formatting in the currency of the data drawn. Amounts stay in minor units; only labels are text. */
function helpers(c: ChartContext, source: { currency: string; decimals: number } | null) {
  const cur = source?.currency ?? c.baseCurrency
  const dec = source?.decimals ?? 2
  const money = (minor: number) => c.formatMoney(minor, cur, dec)
  const axisLabel = (minor: number) => (cur === 'INR' ? compactIndian(minor, dec) : formatMinor(Math.round(minor), dec))
  return {
    cur,
    money,
    axisLabel,
    plain: (minor: number) => formatMinor(minor, dec),
    header: (name: string) => `${name} (${cur})`,
    tooltipMoney: (v: unknown) => money(Number(v)),
    valueAxis: { type: 'value' as const, axisLabel: { formatter: (v: number) => axisLabel(v) } },
    categoryName: (id: string | null) => (id ? (c.category(id)?.name ?? 'Deleted category') : 'No category'),
    stem: (name: string) => `cuneva-${name}-${c.from}-to-${c.to}`,
  }
}
type Helpers = ReturnType<typeof helpers>

const monthName = (m: string) => new Intl.DateTimeFormat('en-IN', { month: 'short', year: '2-digit', timeZone: 'UTC' }).format(new Date(`${m}-01T00:00:00Z`))
const danger = () => cssVarColor('--destructive', '#dc2626')
const list = (slices: Slice[], money: (n: number) => string) => slices.map((s) => `${s.name} ${money(s.value)}`).join(', ')
const barHeight = (n: number) => `${Math.max(160, n * 30 + 40)}px`

function ringOption(c: ChartContext, h: Helpers, data: Slice[], radius: [string, string], centre: string): EChartsOption {
  return {
    tooltip: { trigger: 'item', valueFormatter: h.tooltipMoney },
    legend: { type: 'scroll', bottom: 0 },
    series: [
      {
        type: 'pie',
        radius,
        center: ['50%', centre],
        itemStyle: { borderColor: c.theme.background, borderWidth: 2 },
        label: { show: false },
        data,
      },
    ],
  }
}

/** One bar per slice, the first on top. With `amounts`, each bar ends with its amount. */
function barOption(c: ChartContext, h: Helpers, slices: Slice[], amounts = false): EChartsOption {
  const rows = [...slices].reverse()
  const longest = Math.max(0, ...rows.map((r) => h.money(r.value).length))
  return {
    tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' }, valueFormatter: h.tooltipMoney },
    // The axis leaves room for its own labels, but not for the amounts after the bars.
    grid: { left: 8, right: amounts ? longest * 7 + 12 : 24, top: 8, bottom: 8, containLabel: true },
    xAxis: amounts ? { ...h.valueAxis, splitNumber: 2, splitLine: { show: false } } : h.valueAxis,
    yAxis: { type: 'category', data: rows.map((r) => r.name), axisLabel: { width: 110, overflow: 'truncate', ...(amounts ? { interval: 0 } : {}) } },
    series: [
      {
        type: 'bar',
        barMaxWidth: 20,
        itemStyle: { borderRadius: [0, 4, 4, 0] },
        ...(amounts ? { label: { show: true, position: 'right' as const, color: c.theme.text, fontSize: 11, formatter: (p: { value: unknown }) => h.money(Number(p.value)) } } : {}),
        data: rows.map((r) => ({ value: r.value, itemStyle: { color: r.name === EVERYTHING_ELSE ? c.theme.muted : c.theme.primary } })),
      },
    ],
  }
}

const flow: Builder = (c, h) => {
  const f = sankey(c.insights?.income ?? [], c.insights?.spending ?? [], c.category, c.detail)
  const t = c.theme
  // "Left over" keeps its own colour; spending cycles through the others.
  const spendingColors = t.palette.filter((_, i) => i !== 0 && i !== 2)
  let spendingIndex = 0
  const color = (role: string) => {
    if (role === 'source') return t.palette[0]
    if (role === 'middle') return t.muted
    if (role === 'left') return t.palette[2]
    if (role === 'short') return danger()
    return spendingColors[spendingIndex++ % spendingColors.length]
  }
  // A sliver's label would overlap its neighbours: it keeps its tooltip instead.
  const total = Math.max(f.income, f.spent, 1)
  const size = (name: string) =>
    Math.max(
      f.links.filter((l) => l.source === name).reduce((s, l) => s + l.value, 0),
      f.links.filter((l) => l.target === name).reduce((s, l) => s + l.value, 0),
    )
  const outs = f.links.filter((l) => l.source === MIDDLE).map((l) => `${l.target} ${h.money(l.value)}`)
  return {
    description: `Income on the left, spending ${c.detail ? 'by category' : 'by group'} and what was left on the right, in ${h.cur}.`,
    option: {
      tooltip: {
        trigger: 'item',
        formatter: (p: unknown) => {
          const q = p as { dataType?: string; name: string; value: number; data: { source?: string; target?: string } }
          return q.dataType === 'edge' ? `${q.data.source} → ${q.data.target}: ${h.money(q.value)}` : `${q.name}: ${h.money(q.value)}`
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
          // Without a line height ECharts guesses one from a Chinese character, and the two lines
          // overlap on a computer that has no Chinese font.
          label: { color: t.text, fontSize: 11, lineHeight: 14, formatter: (p: { name: string; value: unknown }) => `${p.name}\n${h.axisLabel(Number(p.value))}` },
          data: f.nodes.map((n) => ({
            name: n.name,
            itemStyle: { color: color(n.role) },
            ...(size(n.name) / total < 0.04 ? { label: { show: false } } : {}),
          })),
          links: f.links,
        },
      ],
    } as EChartsOption,
    label: `Where the money went: ${h.money(f.income)} in, ${h.money(f.spent)} spent. ${outs.join(', ')}.`,
    fileStem: h.stem('flow'),
    csv: () =>
      toCsv(f.links, [
        { header: 'From', value: (l) => l.source },
        { header: 'To', value: (l) => l.target },
        { header: h.header('Amount'), value: (l) => h.plain(l.value) },
      ]),
    empty: !f.links.length,
    height: '360px',
  }
}

const monthToDateView: Builder = (c, h) => {
  const mtd = monthToDate(c.recent?.days ?? [], c.today)
  const current = mtd.current.at(-1) ?? 0
  const before = mtd.previous[mtd.current.length - 1] ?? 0
  // This month's monthly budget (amount + carried in), drawn as a line when one is set. It covers
  // every budget account, so it is left out while the chart shows one account.
  const budget = c.account ? null : (c.budget?.months.find((m) => m.month === c.today.slice(0, 7))?.available ?? null)
  const base = `Spent this month so far: ${h.money(current)}. Last month by the same day: ${h.money(before)}.`
  return {
    description: budget === null ? 'Running total spent, against last month and the 3-month average.' : 'Running total spent, against last month, the 3-month average and your monthly budget.',
    option: {
      tooltip: { trigger: 'axis', valueFormatter: h.tooltipMoney },
      legend: { top: 0 },
      // Four names wrap onto a second line on a phone or in half a tablet's width.
      grid: { left: 8, right: 16, top: budget === null ? 36 : 56, bottom: 8, containLabel: true },
      xAxis: { type: 'category', data: mtd.days.map(String), boundaryGap: false },
      yAxis: h.valueAxis,
      series: [
        { name: 'This month', type: 'line', data: mtd.current, showSymbol: false, lineStyle: { width: 2.5 }, color: c.theme.primary },
        { name: 'Last month', type: 'line', data: mtd.previous, showSymbol: false, lineStyle: { type: [8, 4] }, color: c.theme.palette[1] },
        { name: '3-month average', type: 'line', data: mtd.average, showSymbol: false, lineStyle: { type: 'dotted' }, color: c.theme.muted },
        ...(budget === null
          ? []
          : [{ name: 'Monthly budget', type: 'line' as const, data: mtd.days.map(() => budget), showSymbol: false, lineStyle: { type: 'dashed' as const, width: 1.5 }, color: danger() }]),
      ],
    },
    label: budget === null ? base : `${base} Monthly budget: ${h.money(budget)}.`,
    fileStem: `cuneva-month-to-date-${c.today}`,
    csv: () =>
      toCsv(mtd.days, [
        { header: 'Day of month', value: (d) => String(d) },
        { header: h.header('This month'), value: (d) => (d <= mtd.current.length ? h.plain(mtd.current[d - 1]!) : '') },
        { header: h.header('Last month'), value: (d) => h.plain(mtd.previous[d - 1]!) },
        { header: h.header('3-month average'), value: (d) => h.plain(mtd.average[d - 1]!) },
        ...(budget === null ? [] : [{ header: h.header('Monthly budget'), value: () => h.plain(budget) }]),
      ]),
    empty: !mtd.current.some(Boolean) && !mtd.previous.some(Boolean),
    emptyText: 'Nothing spent in the last four months.',
    height: '280px',
  }
}

const monthlyBudget: Builder = (c, h) => {
  const months = c.budget?.months ?? []
  const s = monthlyBudgetSeries(months, c.today.slice(0, 7), BUDGET_MONTHS)
  const over = months.filter((m) => m.left < 0).length
  const last = months.at(-1)
  return {
    description: 'The last 12 months: what each month had (its amount plus what was left before) and what was spent. A red bar went over; nothing is carried from it.',
    option: {
      tooltip: { trigger: 'axis', valueFormatter: (v: unknown) => (v === null || v === undefined || v === '-' ? '—' : h.money(Number(v))) },
      legend: { top: 0 },
      grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
      xAxis: { type: 'category', data: s.months.map(monthName) },
      yAxis: h.valueAxis,
      series: [
        { name: 'Available', type: 'bar', data: s.available, color: c.theme.palette[0], barGap: '10%' },
        {
          name: 'Spent',
          type: 'bar',
          data: s.spent.map((v, i) => (v === null ? null : { value: v, itemStyle: s.over[i] ? { color: danger() } : undefined })),
          color: c.theme.palette[1],
        },
        { name: 'Carried to next month', type: 'line', data: s.carriedOut, showSymbol: true, symbolSize: 5, color: c.theme.palette[2], connectNulls: false },
      ],
    } as EChartsOption,
    label: `Monthly budget, last ${BUDGET_MONTHS} months: ${months.length} month${months.length === 1 ? '' : 's'} with a budget, ${over} over.${last ? ` ${monthName(last.month)}: ${h.money(last.spent)} spent of ${h.money(last.available)}.` : ''}`,
    fileStem: `cuneva-monthly-budget-${c.today.slice(0, 7)}`,
    csv: () =>
      toCsv(months, [
        { header: 'Month', value: (m) => m.month },
        { header: h.header('Monthly amount'), value: (m) => h.plain(m.amount) },
        { header: h.header('Carried in'), value: (m) => h.plain(m.carried) },
        { header: h.header('Available'), value: (m) => h.plain(m.available) },
        { header: h.header('Spent'), value: (m) => h.plain(m.spent) },
        { header: h.header('Left'), value: (m) => h.plain(m.left) },
      ]),
    empty: !months.length,
    emptyText: 'No monthly budget in the last 12 months. Set one on the Budget page.',
    height: '280px',
  }
}

const noSpending = (c: ChartContext) => !c.insights?.spending.some((s) => s.amount > 0)

const groups: Builder = (c, h) => {
  const tree = spendingTree(c.insights?.spending ?? [], c.category)
  const t = c.theme
  return {
    description: 'Each box is a category; tap a group to zoom in.',
    option: {
      tooltip: { trigger: 'item', valueFormatter: h.tooltipMoney },
      series: [
        {
          type: 'treemap',
          roam: false,
          nodeClick: 'zoomToNode',
          // From edge to edge: the default margin would push the right side out of the card.
          left: 0,
          width: '100%',
          height: '88%',
          top: 0,
          breadcrumb: { show: true, bottom: 0, itemStyle: { color: t.background, borderColor: t.border, textStyle: { color: t.text } } },
          label: { show: true, formatter: '{b}', fontSize: 11 },
          upperLabel: { show: true, height: 20, color: '#fff' },
          itemStyle: { borderColor: t.background, borderWidth: 1, gapWidth: 1 },
          levels: [{ itemStyle: { borderWidth: 2, gapWidth: 2, borderColor: t.background } }, { colorSaturation: [0.35, 0.6] }],
          data: tree,
        },
      ],
    },
    label: `Spending by group: ${list(tree, h.money)}.`,
    fileStem: h.stem('groups'),
    csv: () =>
      toCsv(
        tree.flatMap((g) => g.children!.map((x) => ({ group: g.name, category: x.name, value: x.value }))),
        [
          { header: 'Group', value: (r) => r.group },
          { header: 'Category', value: (r) => r.category },
          { header: h.header('Spent'), value: (r) => h.plain(r.value) },
        ],
      ),
    empty: noSpending(c),
  }
}

const daily: Builder = (c, h) => {
  const t = c.theme
  // At most the last 12 months, so the cells stay readable on a phone.
  const [y, m, d] = c.to.split('-').map(Number) as [number, number, number]
  const yearAgo = new Date(Date.UTC(y - 1, m - 1, d + 1)).toISOString().slice(0, 10)
  const start = c.from > yearAgo ? c.from : yearAgo
  const days = (c.insights?.days ?? []).filter((x) => x.spent > 0 && x.date >= start)
  const values = days.map((x) => x.spent).sort((a, b) => a - b)
  const high = values[Math.floor(values.length * 0.95)] ?? values.at(-1) ?? 1
  return {
    description: `Darker days cost more${start !== c.from ? '; the last 12 months' : ''}.`,
    option: {
      tooltip: {
        trigger: 'item',
        formatter: (p: unknown) => {
          const q = p as { value: [string, number] }
          return `${q.value[0]}: ${h.money(q.value[1])}`
        },
      },
      visualMap: { show: false, min: 0, max: Math.max(high, 1), inRange: { color: [t.border, t.primary] } },
      calendar: {
        range: [start, c.to],
        cellSize: ['auto', 14],
        top: 24,
        left: 28,
        right: 8,
        splitLine: { show: false },
        itemStyle: { color: 'transparent', borderColor: t.background, borderWidth: 2 },
        yearLabel: { show: false },
        dayLabel: { firstDay: 1, nameMap: ['S', 'M', 'T', 'W', 'T', 'F', 'S'], color: t.muted, fontSize: 10 },
        monthLabel: { color: t.muted, fontSize: 10 },
      },
      series: [{ type: 'heatmap', coordinateSystem: 'calendar', data: days.map((x) => [x.date, x.spent]) }],
    },
    label: `Daily spending calendar with ${days.length} days of spending.`,
    fileStem: h.stem('daily'),
    csv: () =>
      toCsv(c.insights?.days ?? [], [
        { header: 'Date', value: (x) => x.date },
        { header: h.header('Income'), value: (x) => h.plain(x.income) },
        { header: h.header('Spent'), value: (x) => h.plain(x.spent) },
      ]),
    empty: !days.length,
    height: '180px',
  }
}

const payees: Builder = (c, h) => {
  const top = foldTop((c.insights?.payees ?? []).map((p) => ({ name: p.id ? p.name : 'No payee', value: p.amount })), 10)
  return {
    description: 'Who you paid most; the rest grouped together.',
    option: barOption(c, h, top),
    label: `Top payees: ${list(top, h.money)}.`,
    fileStem: h.stem('payees'),
    csv: () =>
      toCsv(c.insights?.payees ?? [], [
        { header: 'Payee', value: (p) => (p.id ? p.name : 'No payee') },
        { header: h.header('Spent'), value: (p) => h.plain(p.amount) },
      ]),
    empty: !top.length,
    height: barHeight(top.length),
  }
}

const tags: Builder = (c, h) => {
  const top = foldTop((c.insights?.tags ?? []).map((p) => ({ name: p.name, value: p.amount })), 10)
  return {
    description: 'A transaction with two tags counts under both.',
    option: barOption(c, h, top),
    label: `Spending by tag: ${list(top, h.money)}.`,
    fileStem: h.stem('tags'),
    csv: () =>
      toCsv(c.insights?.tags ?? [], [
        { header: 'Tag', value: (p) => p.name },
        { header: h.header('Spent'), value: (p) => h.plain(p.amount) },
      ]),
    empty: !top.length,
    emptyText: 'No tagged spending in this period.',
    height: barHeight(top.length),
  }
}

const weekdays: Builder = (c, h) => {
  const averages = weekdayAverages(c.insights?.days ?? [], c.from, c.to)
  return {
    description: 'Average spent on each day of the week.',
    option: {
      tooltip: { trigger: 'axis', axisPointer: { type: 'shadow' }, valueFormatter: h.tooltipMoney },
      grid: { left: 8, right: 16, top: 16, bottom: 8, containLabel: true },
      xAxis: { type: 'category', data: [...WEEKDAYS] },
      yAxis: h.valueAxis,
      series: [{ type: 'bar', barMaxWidth: 24, itemStyle: { borderRadius: [4, 4, 0, 0] }, color: c.theme.palette[1], data: averages }],
    },
    label: `Average spending by weekday: ${WEEKDAYS.map((d, i) => `${d} ${h.money(averages[i] ?? 0)}`).join(', ')}.`,
    fileStem: h.stem('weekdays'),
    csv: () =>
      toCsv([...WEEKDAYS], [
        { header: 'Weekday', value: (d) => d },
        { header: h.header('Average spent'), value: (d) => h.plain(averages[WEEKDAYS.indexOf(d)]!) },
      ]),
    empty: noSpending(c),
    height: '240px',
  }
}

const income: Builder = (c, h) => {
  const name = (id: string | null) => (id ? h.categoryName(id) : 'Other income')
  const slices = foldTop((c.insights?.income ?? []).map((i) => ({ name: name(i.categoryId), value: i.amount })), 6)
  return {
    description: 'Money in by income category.',
    option: ringOption(c, h, slices, ['42%', '70%'], '44%'),
    label: `Income sources: ${list(slices, h.money)}.`,
    fileStem: h.stem('income'),
    csv: () =>
      toCsv(c.insights?.income ?? [], [
        { header: 'Category', value: (i) => name(i.categoryId) },
        { header: h.header('Income'), value: (i) => h.plain(i.amount) },
      ]),
    empty: !slices.length,
    emptyText: 'No income in this period.',
    height: '280px',
  }
}

const balances: Builder = (c, h) => {
  // The six accounts with the largest balances at the end; the rest as "Other accounts".
  const all = c.insights?.accounts ?? []
  const size = (a: { balances: number[] }) => Math.abs(a.balances.at(-1) ?? 0)
  const sorted = all.filter((a) => a.balances.some(Boolean)).sort((a, b) => size(b) - size(a))
  const shown = sorted.slice(0, 6).map((a) => ({ name: c.accountName(a.accountId), balances: a.balances }))
  const rest = sorted.slice(6)
  if (rest.length) shown.push({ name: 'Other accounts', balances: rest[0]!.balances.map((_, i) => rest.reduce((t, a) => t + a.balances[i]!, 0)) })
  const months = c.insights?.months ?? []
  return {
    description: "Each account's balance at the end of every month; debts below zero.",
    option: {
      tooltip: { trigger: 'axis', valueFormatter: h.tooltipMoney },
      legend: { type: 'scroll', top: 0 },
      grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
      xAxis: { type: 'category', data: months.map(monthName) },
      yAxis: h.valueAxis,
      series: shown.map((s) => ({ name: s.name, type: 'bar', stack: 'balance', barMaxWidth: 28, data: s.balances })),
    },
    label: `Account balances at the end of each month for ${shown.length} accounts.`,
    fileStem: h.stem('balances'),
    csv: () =>
      toCsv(all, [
        { header: 'Account', value: (a) => c.accountName(a.accountId) },
        ...months.map((m, i) => ({ header: h.header(m), value: (a: { balances: number[] }) => h.plain(a.balances[i] ?? 0) })),
      ]),
    empty: !shown.length,
    height: '320px',
  }
}

// ---------------------------------------------------------------------- reports

/** The parts every report chart shares. */
function reportView(c: ChartContext, h: Helpers, name: string, title: string, rest: Pick<ChartView, 'option' | 'csv' | 'empty'> & Partial<ChartView>): ChartView {
  return {
    description: `In ${h.cur}, at the rate in effect on each date.`,
    label: `${title}, ${c.from} to ${c.to}`,
    fileStem: h.stem(name),
    height: '340px',
    ...rest,
  }
}

const reportAxis = (h: Helpers, months: string[], legend: Row = { top: 0 }) => ({
  tooltip: { trigger: 'axis' as const, valueFormatter: h.tooltipMoney },
  legend,
  grid: { left: 8, right: 16, top: 40, bottom: 8, containLabel: true },
  xAxis: { type: 'category' as const, data: months },
  yAxis: h.valueAxis,
})

const reportSpending: Builder = (c, h) => {
  const spending = c.report?.spending ?? []
  // Every category has its own bar: nothing is folded into “Everything else”.
  const all = spending.map((s) => ({ name: h.categoryName(s.categoryId), value: s.amount }))
  return reportView(c, h, 'spending', 'Spending', {
    option: barOption(c, h, all, true),
    label: `Spending, ${c.from} to ${c.to}: ${list(all, h.money)}.`,
    height: barHeight(all.length),
    csv: () =>
      toCsv(spending, [
        { header: 'Category', value: (s) => h.categoryName(s.categoryId) },
        { header: h.header('Spent'), value: (s) => h.plain(s.amount) },
      ]),
    empty: !spending.length,
  })
}

/** Income vs expense and cash flow export the same months. */
const monthsCsv = (c: ChartContext, h: Helpers) => () =>
  toCsv(c.report?.months ?? [], [
    { header: 'Month', value: (m) => m.month },
    { header: h.header('Income'), value: (m) => h.plain(m.income) },
    { header: h.header('Expense'), value: (m) => h.plain(m.expense) },
    { header: h.header('Net'), value: (m) => h.plain(m.net) },
  ])
const noFlow = (c: ChartContext) => (c.report?.months ?? []).every((m) => m.income === 0 && m.expense === 0)
const reportMonths = (c: ChartContext) => (c.report?.months ?? []).map((m) => monthName(m.month))

const reportFlow: Builder = (c, h) =>
  reportView(c, h, 'flow', 'Income vs expense', {
    option: {
      ...reportAxis(h, reportMonths(c)),
      series: [
        { name: 'Income', type: 'bar', data: (c.report?.months ?? []).map((m) => m.income), itemStyle: { color: c.theme.palette[1] } },
        { name: 'Expense', type: 'bar', data: (c.report?.months ?? []).map((m) => -m.expense), itemStyle: { color: c.theme.palette[4] } },
      ],
    },
    csv: monthsCsv(c, h),
    empty: noFlow(c),
  })

const reportCash: Builder = (c, h) => {
  let running = 0
  const months = c.report?.months ?? []
  return reportView(c, h, 'cash', 'Cash flow', {
    option: {
      ...reportAxis(h, reportMonths(c)),
      series: [
        { name: 'Net for the month', type: 'bar', data: months.map((m) => ({ value: m.net, itemStyle: { color: m.net < 0 ? c.theme.palette[4] : c.theme.palette[1] } })) },
        { name: 'Running total', type: 'line', smooth: true, data: months.map((m) => (running += m.net)), itemStyle: { color: c.theme.primary } },
      ],
    },
    csv: monthsCsv(c, h),
    empty: noFlow(c),
  })
}

const reportWorth: Builder = (c, h) => {
  const points = c.report?.netWorth ?? []
  return reportView(c, h, 'worth', 'Net worth', {
    option: {
      ...reportAxis(h, points.map((p) => monthName(p.date.slice(0, 7)))),
      series: [
        { name: 'Assets', type: 'bar', stack: 'worth', data: points.map((p) => p.assets), itemStyle: { color: c.theme.palette[1] } },
        { name: 'Debts', type: 'bar', stack: 'worth', data: points.map((p) => p.liabilities), itemStyle: { color: c.theme.palette[4] } },
        { name: 'Net worth', type: 'line', data: points.map((p) => p.net), itemStyle: { color: c.theme.primary } },
      ],
    },
    csv: () =>
      toCsv(points, [
        { header: 'Date', value: (p) => p.date },
        { header: h.header('Assets'), value: (p) => h.plain(p.assets) },
        { header: h.header('Debts'), value: (p) => h.plain(p.liabilities) },
        { header: h.header('Net worth'), value: (p) => h.plain(p.net) },
      ]),
    empty: points.every((p) => p.assets === 0 && p.liabilities === 0),
  })
}

const reportTrends: Builder = (c, h) => {
  const r = c.report
  return reportView(c, h, 'trends', 'Trends', {
    option: {
      ...reportAxis(h, reportMonths(c), { type: 'scroll', top: 0 }),
      series: (r?.spending ?? []).slice(0, 5).map(({ categoryId: id }) => ({
        name: h.categoryName(id),
        type: 'line',
        smooth: true,
        data: r!.months.map((m) => r!.trends.find((t) => t.month === m.month && t.categoryId === id)?.amount ?? 0),
      })),
    },
    csv: () =>
      toCsv(r?.trends ?? [], [
        { header: 'Month', value: (t) => t.month },
        { header: 'Category', value: (t) => h.categoryName(t.categoryId) },
        { header: h.header('Spent'), value: (t) => h.plain(t.amount) },
      ]),
    empty: !r?.spending.length,
  })
}

const BUILDERS: Record<ChartId, { build: Builder; source: keyof ChartData }> = {
  flow: { build: flow, source: 'insights' },
  'month-to-date': { build: monthToDateView, source: 'recent' },
  'monthly-budget': { build: monthlyBudget, source: 'budget' },
  groups: { build: groups, source: 'insights' },
  daily: { build: daily, source: 'insights' },
  payees: { build: payees, source: 'insights' },
  tags: { build: tags, source: 'insights' },
  weekdays: { build: weekdays, source: 'insights' },
  income: { build: income, source: 'insights' },
  balances: { build: balances, source: 'insights' },
  'report-spending': { build: reportSpending, source: 'report' },
  'report-flow': { build: reportFlow, source: 'report' },
  'report-cash': { build: reportCash, source: 'report' },
  'report-worth': { build: reportWorth, source: 'report' },
  'report-trends': { build: reportTrends, source: 'report' },
}

/** One chart, ready for `ChartCard`: what to draw, what to read aloud and what to export. */
export function chartView(id: ChartId, context: ChartContext): ChartView {
  const { build, source } = BUILDERS[id]
  return build(context, helpers(context, context[source]))
}
