import type { EChartsOption } from 'echarts'
import type { ChartTheme } from '@/composables/useChartTheme'
import { createRng, hashString } from '@/lib/random'
import { worldCountryNames } from '@/lib/worldMap'

/** A user-adjustable control rendered by the chart page. */
export type ChartControl =
  | { id: string; label: string; type: 'switch'; default: boolean }
  | { id: string; label: string; type: 'select'; options: { value: string; label: string }[]; default: string }
  | { id: string; label: string; type: 'slider'; min: number; max: number; step: number; default: number; unit?: string }
  | { id: string; label: string; type: 'series'; default?: string[] }

export type ControlValues = Record<string, boolean | string | number | string[]>

export interface ChartContext {
  dataset: string
  values: ControlValues
  theme: ChartTheme
}

export interface ChartDemo {
  slug: string
  title: string
  description: string
  datasets: { id: string; label: string }[]
  controls: ChartControl[]
  /** Series names for the `series` filter control, per dataset. */
  seriesFor?: (dataset: string) => string[]
  build: (ctx: ChartContext) => EChartsOption
  /** Set when the demo needs a GeoJSON map registered first. */
  needsWorldMap?: boolean
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
const REGIONS = ['North America', 'Europe', 'Asia Pacific', 'Latin America', 'Middle East', 'Africa']
const PRODUCTS = ['Starter', 'Pro', 'Team', 'Enterprise']
const CHANNELS = ['Organic', 'Paid search', 'Social', 'Referral', 'Email', 'Direct']

/** Seeded random walk with optional trend and seasonality. */
export function walk(seed: string, length: number, start: number, volatility: number, trend = 0): number[] {
  const rng = createRng(hashString(seed))
  const out: number[] = []
  let v = start
  for (let i = 0; i < length; i++) {
    v = Math.max(0, v + trend + (rng.next() - 0.5) * volatility + Math.sin(i / 2) * volatility * 0.15)
    out.push(Math.round(v))
  }
  return out
}

type V = ChartContext['values'][string] | undefined
const bool = (v: V) => v === true
const num = (v: V, fallback: number) => (typeof v === 'number' ? v : fallback)
const str = (v: V, fallback: string) => (typeof v === 'string' ? v : fallback)
const list = (v: V) => (Array.isArray(v) ? v : undefined)

const legend = (ctx: ChartContext, extra: Record<string, unknown> = {}) =>
  bool(ctx.values.legend) ? { top: 0, type: 'scroll' as const, ...extra } : undefined
const tooltipAxis = { trigger: 'axis' as const }
const grid = (ctx: ChartContext) => ({ left: 8, right: 16, bottom: 8, top: bool(ctx.values.legend) ? 40 : 16, containLabel: true })

const legendControl: ChartControl = { id: 'legend', label: 'Legend', type: 'switch', default: true }
const labelsControl: ChartControl = { id: 'labels', label: 'Data labels', type: 'switch', default: false }
const seriesControl: ChartControl = { id: 'series', label: 'Series', type: 'series' }
const rangeControl: ChartControl = { id: 'range', label: 'Months shown', type: 'slider', min: 3, max: 12, step: 1, default: 12 }

/** Monthly multi-series data used by the line/area/bar family. */
function monthlySeries(dataset: string): Record<string, number[]> {
  switch (dataset) {
    case 'traffic':
      return Object.fromEntries(CHANNELS.slice(0, 4).map((c, i) => [c, walk(`traffic-${c}`, 12, 4000 + i * 1500, 1600, 120)]))
    case 'regions':
      return Object.fromEntries(REGIONS.slice(0, 4).map((r, i) => [r, walk(`region-${r}`, 12, 30 + i * 12, 14, 2)]))
    default:
      return Object.fromEntries(PRODUCTS.map((p, i) => [p, walk(`revenue-${p}`, 12, 18 + i * 14, 10, 1.6)]))
  }
}
const monthlyDatasets = [
  { id: 'revenue', label: 'Revenue by plan ($k)' },
  { id: 'traffic', label: 'Visits by channel' },
  { id: 'regions', label: 'Orders by region' },
]

function filteredMonthly(ctx: ChartContext) {
  const data = monthlySeries(ctx.dataset)
  const selected = list(ctx.values.series) ?? Object.keys(data)
  const months = num(ctx.values.range, 12)
  return {
    categories: MONTHS.slice(12 - months),
    series: Object.entries(data)
      .filter(([name]) => selected.includes(name))
      .map(([name, values]) => ({ name, values: values.slice(12 - months) })),
  }
}

function lineFamily(kind: 'line' | 'area' | 'stacked-area'): ChartDemo['build'] {
  return (ctx) => {
    const { categories, series } = filteredMonthly(ctx)
    const area = kind !== 'line'
    return {
      tooltip: tooltipAxis,
      legend: legend(ctx),
      grid: grid(ctx),
      xAxis: { type: 'category', boundaryGap: false, data: categories },
      yAxis: { type: 'value' },
      dataZoom: bool(ctx.values.zoom) ? [{ type: 'inside' }, { type: 'slider', height: 18, bottom: 0 }] : undefined,
      series: series.map((s) => ({
        name: s.name,
        type: 'line',
        data: s.values,
        smooth: bool(ctx.values.smooth),
        showSymbol: bool(ctx.values.markers),
        stack: kind === 'stacked-area' ? 'total' : undefined,
        areaStyle: area ? { opacity: kind === 'stacked-area' ? 0.55 : 0.18 } : undefined,
        emphasis: { focus: 'series' },
        label: { show: bool(ctx.values.labels), position: 'top' },
        markLine: kind === 'line' && bool(ctx.values.average) ? { data: [{ type: 'average', name: 'Avg' }], symbol: 'none' } : undefined,
      })),
    }
  }
}

function barFamily(kind: 'bar' | 'grouped' | 'stacked' | 'horizontal'): ChartDemo['build'] {
  return (ctx) => {
    const { categories, series } = filteredMonthly(ctx)
    const horizontal = kind === 'horizontal'
    const used = kind === 'bar' ? series.slice(0, 1) : series
    const category = { type: 'category' as const, data: categories }
    const value = { type: 'value' as const }
    const sort = horizontal && str(ctx.values.sort, 'none') !== 'none'
    let cats = categories
    let data = used
    if (sort && used[0]) {
      const order = categories.map((c, i) => ({ c, i, v: used.reduce((sum, s) => sum + (s.values[i] ?? 0), 0) }))
      order.sort((a, b) => (str(ctx.values.sort, 'asc') === 'asc' ? a.v - b.v : b.v - a.v))
      cats = order.map((o) => o.c)
      data = used.map((s) => ({ ...s, values: order.map((o) => s.values[o.i] ?? 0) }))
    }
    return {
      tooltip: { ...tooltipAxis, axisPointer: { type: 'shadow' } },
      legend: legend(ctx),
      grid: grid(ctx),
      xAxis: horizontal ? value : { ...category, data: cats },
      yAxis: horizontal ? { ...category, data: cats } : value,
      series: data.map((s) => ({
        name: s.name,
        type: 'bar',
        data: s.values,
        stack: kind === 'stacked' || (horizontal && bool(ctx.values.stack)) ? 'total' : undefined,
        barMaxWidth: 36,
        itemStyle: { borderRadius: kind === 'stacked' ? 0 : horizontal ? [0, 4, 4, 0] : [4, 4, 0, 0] },
        emphasis: { focus: 'series' },
        label: { show: bool(ctx.values.labels), position: kind === 'stacked' ? 'inside' : horizontal ? 'right' : 'top' },
      })),
    }
  }
}

function shares(dataset: string): { name: string; value: number }[] {
  const rng = createRng(hashString(`share-${dataset}`))
  const names = dataset === 'devices' ? ['Desktop', 'Mobile', 'Tablet', 'TV', 'Other'] : dataset === 'regions' ? REGIONS : CHANNELS
  return names.map((name) => ({ name, value: rng.int(80, 900) }))
}
const shareDatasets = [
  { id: 'channels', label: 'Traffic sources' },
  { id: 'devices', label: 'Devices' },
  { id: 'regions', label: 'Revenue by region' },
]

function pieFamily(donut: boolean): ChartDemo['build'] {
  return (ctx) => {
    const selected = list(ctx.values.series)
    const data = shares(ctx.dataset).filter((d) => !selected || selected.includes(d.name))
    const total = data.reduce((s, d) => s + d.value, 0)
    return {
      tooltip: { trigger: 'item', formatter: '{b}: {c} ({d}%)' },
      legend: legend(ctx, { orient: 'horizontal', bottom: 0, top: undefined }),
      title: donut
        ? { text: total.toLocaleString(), subtext: 'Total', left: 'center', top: '40%', textStyle: { color: ctx.theme.text, fontSize: 22 }, subtextStyle: { color: ctx.theme.muted } }
        : undefined,
      series: [
        {
          type: 'pie',
          radius: donut ? ['48%', '72%'] : ['0%', '72%'],
          center: ['50%', '46%'],
          roseType: str(ctx.values.rose, 'off') === 'off' ? undefined : (str(ctx.values.rose, 'radius') as 'radius' | 'area'),
          padAngle: donut ? 2 : 0,
          itemStyle: { borderRadius: donut ? 6 : 2, borderColor: ctx.theme.background, borderWidth: 2 },
          label: { show: bool(ctx.values.labels), color: ctx.theme.text, formatter: '{b}\n{d}%' },
          data,
        },
      ],
    }
  }
}

const RADAR_AXES = ['Performance', 'Accessibility', 'Security', 'Usability', 'Reliability', 'Cost']

const CANDLE_DAYS = 120
function candles(dataset: string) {
  const rng = createRng(hashString(`ohlc-${dataset}`))
  let price = dataset === 'crypto' ? 420 : 128
  const vol = dataset === 'crypto' ? 18 : 3
  const start = Date.UTC(2026, 0, 2)
  const rows: { date: string; ohlc: [number, number, number, number]; volume: number }[] = []
  for (let i = 0; i < CANDLE_DAYS; i++) {
    const open = price
    const close = Math.max(1, open + (rng.next() - 0.48) * vol * 2)
    const high = Math.max(open, close) + rng.next() * vol
    const low = Math.max(0.5, Math.min(open, close) - rng.next() * vol)
    price = close
    const d = new Date(start + i * 86_400_000)
    rows.push({ date: d.toISOString().slice(0, 10), ohlc: [open, close, low, high].map((n) => +n.toFixed(2)) as [number, number, number, number], volume: rng.int(1000, 9000) })
  }
  return rows
}

function movingAverage(values: number[], window: number): (number | '-')[] {
  return values.map((_, i) => {
    if (i < window - 1) return '-'
    const slice = values.slice(i - window + 1, i + 1)
    return +(slice.reduce((a, b) => a + b, 0) / window).toFixed(2)
  })
}

/** Deterministic per-country demo metric. Labelled as synthetic data in the UI. */
export function countryMetric(name: string, dataset: string): number {
  const rng = createRng(hashString(`${dataset}-${name}`))
  return dataset === 'adoption' ? rng.int(5, 98) : rng.int(1, 500)
}

export const CHART_DEMOS: ChartDemo[] = [
  {
    slug: 'line',
    title: 'Line',
    description: 'Trends over time with smoothing, markers, average reference lines and zoom.',
    datasets: monthlyDatasets,
    seriesFor: (d) => Object.keys(monthlySeries(d)),
    controls: [legendControl, seriesControl, rangeControl, { id: 'smooth', label: 'Smooth', type: 'switch', default: true }, { id: 'markers', label: 'Markers', type: 'switch', default: false }, { id: 'average', label: 'Average line', type: 'switch', default: false }, { id: 'zoom', label: 'Zoom slider', type: 'switch', default: false }, labelsControl],
    build: lineFamily('line'),
  },
  {
    slug: 'area',
    title: 'Area',
    description: 'Filled trend lines that emphasise volume.',
    datasets: monthlyDatasets,
    seriesFor: (d) => Object.keys(monthlySeries(d)),
    controls: [legendControl, seriesControl, rangeControl, { id: 'smooth', label: 'Smooth', type: 'switch', default: true }, { id: 'markers', label: 'Markers', type: 'switch', default: false }],
    build: lineFamily('area'),
  },
  {
    slug: 'stacked-area',
    title: 'Stacked Area',
    description: 'Cumulative composition of several series.',
    datasets: monthlyDatasets,
    seriesFor: (d) => Object.keys(monthlySeries(d)),
    controls: [legendControl, seriesControl, rangeControl, { id: 'smooth', label: 'Smooth', type: 'switch', default: false }],
    build: lineFamily('stacked-area'),
  },
  {
    slug: 'bar',
    title: 'Bar',
    description: 'Single-series comparison across categories.',
    datasets: monthlyDatasets,
    controls: [rangeControl, labelsControl],
    build: barFamily('bar'),
  },
  {
    slug: 'grouped-bar',
    title: 'Grouped Bar',
    description: 'Side-by-side series per category.',
    datasets: monthlyDatasets,
    seriesFor: (d) => Object.keys(monthlySeries(d)),
    controls: [legendControl, seriesControl, rangeControl, labelsControl],
    build: barFamily('grouped'),
  },
  {
    slug: 'stacked-bar',
    title: 'Stacked Bar',
    description: 'Part-to-whole totals per category.',
    datasets: monthlyDatasets,
    seriesFor: (d) => Object.keys(monthlySeries(d)),
    controls: [legendControl, seriesControl, rangeControl, labelsControl],
    build: barFamily('stacked'),
  },
  {
    slug: 'horizontal-bar',
    title: 'Horizontal Bar',
    description: 'Ranked comparisons with long category names.',
    datasets: monthlyDatasets,
    seriesFor: (d) => Object.keys(monthlySeries(d)),
    controls: [
      legendControl,
      seriesControl,
      rangeControl,
      { id: 'sort', label: 'Sort', type: 'select', default: 'desc', options: [{ value: 'none', label: 'Original order' }, { value: 'asc', label: 'Ascending' }, { value: 'desc', label: 'Descending' }] },
      { id: 'stack', label: 'Stack series', type: 'switch', default: true },
      labelsControl,
    ],
    build: barFamily('horizontal'),
  },
  {
    slug: 'pie',
    title: 'Pie',
    description: 'Proportions of a whole, optionally as a Nightingale rose.',
    datasets: shareDatasets,
    seriesFor: (d) => shares(d).map((s) => s.name),
    controls: [legendControl, seriesControl, { id: 'labels', label: 'Data labels', type: 'switch', default: true }, { id: 'rose', label: 'Rose mode', type: 'select', default: 'off', options: [{ value: 'off', label: 'Off' }, { value: 'radius', label: 'Radius' }, { value: 'area', label: 'Area' }] }],
    build: pieFamily(false),
  },
  {
    slug: 'donut',
    title: 'Donut',
    description: 'Proportions with a central total.',
    datasets: shareDatasets,
    seriesFor: (d) => shares(d).map((s) => s.name),
    controls: [legendControl, seriesControl, labelsControl],
    build: pieFamily(true),
  },
  {
    slug: 'radar',
    title: 'Radar',
    description: 'Multi-dimensional comparison of products.',
    datasets: [
      { id: 'frameworks', label: 'Framework scores' },
      { id: 'teams', label: 'Team health' },
    ],
    seriesFor: (d) => (d === 'teams' ? ['Platform', 'Mobile', 'Growth'] : ['Tauri', 'Electron', 'Native']),
    controls: [legendControl, seriesControl, { id: 'shape', label: 'Shape', type: 'select', default: 'polygon', options: [{ value: 'polygon', label: 'Polygon' }, { value: 'circle', label: 'Circle' }] }, { id: 'fill', label: 'Fill areas', type: 'switch', default: true }],
    build: (ctx) => {
      const names = ctx.dataset === 'teams' ? ['Platform', 'Mobile', 'Growth'] : ['Tauri', 'Electron', 'Native']
      const selected = list(ctx.values.series) ?? names
      return {
        tooltip: { trigger: 'item' },
        legend: legend(ctx),
        radar: {
          indicator: RADAR_AXES.map((name) => ({ name, max: 100 })),
          shape: str(ctx.values.shape, 'polygon') as 'polygon' | 'circle',
          center: ['50%', '55%'],
          radius: '65%',
          axisName: { color: ctx.theme.muted },
          splitLine: { lineStyle: { color: ctx.theme.border } },
          splitArea: { show: false },
          axisLine: { lineStyle: { color: ctx.theme.border } },
        },
        series: [
          {
            type: 'radar',
            data: names
              .filter((n) => selected.includes(n))
              .map((name) => {
                const rng = createRng(hashString(`${ctx.dataset}-${name}`))
                return { name, value: RADAR_AXES.map(() => rng.int(45, 98)), areaStyle: bool(ctx.values.fill) ? { opacity: 0.18 } : undefined }
              }),
          },
        ],
      }
    },
  },
  {
    slug: 'scatter',
    title: 'Scatter',
    description: 'Correlation between two measures, by segment.',
    datasets: [
      { id: 'sessions', label: 'Session length vs. conversion' },
      { id: 'height', label: 'Response time vs. payload' },
    ],
    seriesFor: () => ['Segment A', 'Segment B', 'Segment C'],
    controls: [legendControl, seriesControl, { id: 'points', label: 'Points per segment', type: 'slider', min: 20, max: 200, step: 10, default: 80 }, { id: 'trend', label: 'Mean markers', type: 'switch', default: false }],
    build: (ctx) => {
      const selected = list(ctx.values.series) ?? ['Segment A', 'Segment B', 'Segment C']
      const points = num(ctx.values.points, 80)
      return {
        tooltip: { trigger: 'item' },
        legend: legend(ctx),
        grid: grid(ctx),
        xAxis: { type: 'value', name: ctx.dataset === 'sessions' ? 'Minutes' : 'KB', scale: true },
        yAxis: { type: 'value', name: ctx.dataset === 'sessions' ? 'Conversion %' : 'ms', scale: true },
        series: ['Segment A', 'Segment B', 'Segment C']
          .filter((n) => selected.includes(n))
          .map((name, i) => {
            const rng = createRng(hashString(`${ctx.dataset}-${name}`))
            return {
              name,
              type: 'scatter',
              symbolSize: 8,
              data: Array.from({ length: points }, () => {
                const x = rng.float(1 + i * 3, 12 + i * 4, 1)
                return [x, +(x * (0.6 + i * 0.25) + rng.float(-4, 4, 1)).toFixed(1)]
              }),
              markPoint: bool(ctx.values.trend) ? { data: [{ type: 'average', name: 'Mean', valueDim: 'y' }] } : undefined,
            }
          }),
      }
    },
  },
  {
    slug: 'bubble',
    title: 'Bubble',
    description: 'Three dimensions: position plus bubble size.',
    datasets: [
      { id: 'countries', label: 'GDP vs. life expectancy (synthetic)' },
      { id: 'products', label: 'Price vs. rating (synthetic)' },
    ],
    controls: [legendControl, { id: 'scale', label: 'Bubble scale', type: 'slider', min: 0.5, max: 2, step: 0.1, default: 1 }, labelsControl],
    build: (ctx) => {
      const rng = createRng(hashString(`bubble-${ctx.dataset}`))
      const names = ctx.dataset === 'countries' ? ['Aurelia', 'Borealis', 'Caldera', 'Dunmore', 'Elysia', 'Fjordland', 'Galeria', 'Halcyon', 'Ivoria', 'Jadeport'] : ['Atlas', 'Beacon', 'Cobalt', 'Drift', 'Ember', 'Flux', 'Glide', 'Halo']
      const scale = num(ctx.values.scale, 1)
      return {
        tooltip: { trigger: 'item', formatter: (p: unknown) => { const d = (p as { data: [number, number, number, string] }).data; return `${d[3]}<br/>x: ${d[0]} · y: ${d[1]} · size: ${d[2]}` } },
        legend: legend(ctx),
        grid: grid(ctx),
        xAxis: { type: 'value', scale: true, name: ctx.dataset === 'countries' ? 'GDP per capita ($k)' : 'Price ($)' },
        yAxis: { type: 'value', scale: true, name: ctx.dataset === 'countries' ? 'Life expectancy' : 'Rating' },
        series: [
          {
            name: ctx.dataset === 'countries' ? 'Countries' : 'Products',
            type: 'scatter',
            data: names.map((n) => [rng.int(5, 80), rng.float(60, 86, 1), rng.int(5, 140), n]),
            symbolSize: (d: number[]) => Math.sqrt(d[2] ?? 1) * 5 * scale,
            itemStyle: { opacity: 0.75 },
            label: { show: bool(ctx.values.labels), formatter: (p: unknown) => String((p as { data: unknown[] }).data[3]), position: 'top' },
          },
        ],
      }
    },
  },
  {
    slug: 'heatmap',
    title: 'Heatmap',
    description: 'Intensity across two categorical dimensions.',
    datasets: [
      { id: 'activity', label: 'Activity by weekday and hour' },
      { id: 'errors', label: 'Errors by service and hour' },
    ],
    controls: [{ id: 'labels', label: 'Cell values', type: 'switch', default: false }, { id: 'hours', label: 'Hours shown', type: 'slider', min: 6, max: 24, step: 1, default: 24 }],
    build: (ctx) => {
      const rows = ctx.dataset === 'errors' ? ['API', 'Auth', 'Billing', 'Search', 'Storage', 'Web'] : ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
      const hours = Array.from({ length: num(ctx.values.hours, 24) }, (_, h) => `${String(h).padStart(2, '0')}:00`)
      const rng = createRng(hashString(`heat-${ctx.dataset}`))
      const data: [number, number, number][] = []
      rows.forEach((_, y) => hours.forEach((__, x) => data.push([x, y, Math.round(Math.max(0, Math.sin((x - 6) / 4) * 40 + rng.int(0, 50)))])))
      const max = Math.max(...data.map((d) => d[2]))
      return {
        tooltip: { position: 'top' },
        grid: { left: 8, right: 16, top: 8, bottom: 56, containLabel: true },
        xAxis: { type: 'category', data: hours, splitArea: { show: true } },
        yAxis: { type: 'category', data: rows, splitArea: { show: true } },
        visualMap: { min: 0, max, calculable: true, orient: 'horizontal', left: 'center', bottom: 0, inRange: { color: [ctx.theme.background, ctx.theme.palette[0] ?? ctx.theme.primary] }, textStyle: { color: ctx.theme.muted } },
        series: [{ type: 'heatmap', data, label: { show: bool(ctx.values.labels), fontSize: 9 }, emphasis: { itemStyle: { shadowBlur: 8 } } }],
      }
    },
  },
  {
    slug: 'treemap',
    title: 'Treemap',
    description: 'Hierarchical proportions with drill-down.',
    datasets: [
      { id: 'disk', label: 'Disk usage by folder' },
      { id: 'budget', label: 'Budget by department' },
    ],
    controls: [{ id: 'breadcrumb', label: 'Breadcrumb', type: 'switch', default: true }, { id: 'depth', label: 'Visible depth', type: 'slider', min: 1, max: 2, step: 1, default: 2 }],
    build: (ctx) => {
      const rng = createRng(hashString(`tree-${ctx.dataset}`))
      const groups: Record<string, string[]> = ctx.dataset === 'budget'
        ? { Engineering: ['Platform', 'Mobile', 'Web', 'QA'], Marketing: ['Brand', 'Events', 'Content'], Sales: ['EMEA', 'Americas', 'APAC'], Operations: ['Facilities', 'IT', 'Legal'] }
        : { src: ['components', 'pages', 'stores', 'assets'], 'src-tauri': ['target', 'src', 'icons'], node_modules: ['echarts', 'tiptap', 'vue', 'others'], docs: ['images', 'guides'] }
      return {
        tooltip: { formatter: '{b}: {c}' },
        series: [
          {
            type: 'treemap',
            roam: false,
            leafDepth: num(ctx.values.depth, 2) === 1 ? 1 : undefined,
            breadcrumb: { show: bool(ctx.values.breadcrumb), itemStyle: { color: ctx.theme.background, borderColor: ctx.theme.border, textStyle: { color: ctx.theme.text } } },
            itemStyle: { borderColor: ctx.theme.background, borderWidth: 2, gapWidth: 2 },
            upperLabel: { show: true, height: 22, color: '#fff' },
            levels: [{ itemStyle: { borderWidth: 0, gapWidth: 4 } }, { colorSaturation: [0.35, 0.6], itemStyle: { gapWidth: 2 } }],
            data: Object.entries(groups).map(([name, children]) => ({ name, children: children.map((c) => ({ name: c, value: rng.int(20, 400) })) })),
          },
        ],
      }
    },
  },
  {
    slug: 'funnel',
    title: 'Funnel',
    description: 'Conversion through sequential stages.',
    datasets: [
      { id: 'signup', label: 'Sign-up funnel' },
      { id: 'checkout', label: 'Checkout funnel' },
    ],
    controls: [legendControl, { id: 'sort', label: 'Sort', type: 'select', default: 'descending', options: [{ value: 'descending', label: 'Descending' }, { value: 'ascending', label: 'Ascending' }] }, { id: 'labels', label: 'Percent labels', type: 'switch', default: true }],
    build: (ctx) => {
      const stages = ctx.dataset === 'checkout' ? ['Cart', 'Shipping', 'Payment', 'Review', 'Purchased'] : ['Visited', 'Signed up', 'Activated', 'Subscribed', 'Retained']
      const rng = createRng(hashString(`funnel-${ctx.dataset}`))
      let v = 100
      const data = stages.map((name, i) => {
        if (i > 0) v = Math.round(v * rng.float(0.5, 0.85))
        return { name, value: v }
      })
      return {
        tooltip: { trigger: 'item', formatter: '{b}: {c}%' },
        legend: legend(ctx),
        series: [{ type: 'funnel', top: bool(ctx.values.legend) ? 48 : 16, bottom: 16, left: '10%', width: '80%', sort: str(ctx.values.sort, 'descending') as 'descending' | 'ascending', gap: 3, label: { show: bool(ctx.values.labels), position: 'inside', formatter: '{b}: {c}%' }, itemStyle: { borderColor: ctx.theme.background, borderWidth: 1 }, data }],
      }
    },
  },
  {
    slug: 'gauge',
    title: 'Gauge',
    description: 'A single KPI against a target range.',
    datasets: [
      { id: 'cpu', label: 'CPU usage (%)' },
      { id: 'nps', label: 'Net promoter score' },
    ],
    controls: [{ id: 'value', label: 'Value', type: 'slider', min: 0, max: 100, step: 1, default: 64 }, { id: 'progress', label: 'Progress style', type: 'switch', default: true }],
    build: (ctx) => {
      const value = num(ctx.values.value, 64)
      const [ok, warn, bad] = [ctx.theme.palette[2] ?? '#22c55e', ctx.theme.palette[3] ?? '#f59e0b', ctx.theme.palette[4] ?? '#ef4444']
      const stops: [number, string][] = ctx.dataset === 'nps' ? [[0.3, bad], [0.7, warn], [1, ok]] : [[0.6, ok], [0.85, warn], [1, bad]]
      return {
        series: [
          {
            type: 'gauge',
            min: 0,
            max: 100,
            progress: { show: bool(ctx.values.progress), width: 14, itemStyle: { color: ctx.theme.primary } },
            axisLine: { lineStyle: { width: 14, color: bool(ctx.values.progress) ? [[1, ctx.theme.border]] : stops } },
            axisTick: { show: false },
            splitLine: { length: 10, lineStyle: { color: ctx.theme.muted, width: 1 } },
            axisLabel: { color: ctx.theme.muted, distance: 20 },
            pointer: { show: !bool(ctx.values.progress), itemStyle: { color: ctx.theme.text } },
            anchor: { show: !bool(ctx.values.progress), size: 12, itemStyle: { color: ctx.theme.text } },
            title: { color: ctx.theme.muted, offsetCenter: [0, '72%'] },
            detail: { valueAnimation: true, fontSize: 32, color: ctx.theme.text, offsetCenter: [0, '30%'], formatter: ctx.dataset === 'nps' ? '{value}' : '{value}%' },
            data: [{ value, name: ctx.dataset === 'nps' ? 'NPS' : 'CPU' }],
          },
        ],
      }
    },
  },
  {
    slug: 'candlestick',
    title: 'Candlestick',
    description: 'OHLC prices with moving averages and zoom (synthetic market data).',
    datasets: [
      { id: 'stock', label: 'ACME Corp (synthetic)' },
      { id: 'crypto', label: 'LabCoin (synthetic)' },
    ],
    controls: [legendControl, { id: 'ma', label: 'Moving averages', type: 'switch', default: true }, { id: 'zoom', label: 'Zoom slider', type: 'switch', default: true }, { id: 'days', label: 'Days', type: 'slider', min: 20, max: CANDLE_DAYS, step: 10, default: 90 }],
    build: (ctx) => {
      const rows = candles(ctx.dataset).slice(-num(ctx.values.days, 90))
      const closes = rows.map((r) => r.ohlc[1])
      const up = ctx.theme.palette[2] ?? '#22c55e'
      const down = ctx.theme.palette[4] ?? '#ef4444'
      return {
        tooltip: { trigger: 'axis', axisPointer: { type: 'cross' } },
        legend: legend(ctx),
        grid: { ...grid(ctx), bottom: bool(ctx.values.zoom) ? 40 : 8 },
        xAxis: { type: 'category', data: rows.map((r) => r.date), boundaryGap: true },
        yAxis: { type: 'value', scale: true },
        dataZoom: bool(ctx.values.zoom) ? [{ type: 'inside', start: 40, end: 100 }, { type: 'slider', height: 18, bottom: 4, start: 40, end: 100 }] : undefined,
        series: [
          { name: 'Price', type: 'candlestick', data: rows.map((r) => r.ohlc), itemStyle: { color: up, color0: down, borderColor: up, borderColor0: down } },
          ...(bool(ctx.values.ma)
            ? [5, 20].map((w) => ({ name: `MA${w}`, type: 'line' as const, data: movingAverage(closes, w), smooth: true, showSymbol: false, lineStyle: { width: 1.5 } }))
            : []),
        ],
      }
    },
  },
  {
    slug: 'calendar-heatmap',
    title: 'Calendar Heatmap',
    description: 'Daily values laid out on a calendar year.',
    datasets: [
      { id: 'commits', label: 'Commits per day' },
      { id: 'sales', label: 'Orders per day' },
    ],
    controls: [{ id: 'year', label: 'Year', type: 'select', default: '2026', options: [{ value: '2025', label: '2025' }, { value: '2026', label: '2026' }] }, { id: 'weekends', label: 'Include weekends', type: 'switch', default: true }],
    build: (ctx) => {
      const year = Number(str(ctx.values.year, '2026'))
      const rng = createRng(hashString(`cal-${ctx.dataset}-${year}`))
      const data: [string, number][] = []
      for (let t = Date.UTC(year, 0, 1); t < Date.UTC(year + 1, 0, 1); t += 86_400_000) {
        const d = new Date(t)
        const weekend = d.getUTCDay() === 0 || d.getUTCDay() === 6
        if (weekend && !bool(ctx.values.weekends)) continue
        data.push([d.toISOString().slice(0, 10), weekend ? rng.int(0, 4) : rng.int(0, 20)])
      }
      return {
        tooltip: { formatter: (p: unknown) => { const v = (p as { value: [string, number] }).value; return `${v[0]}: ${v[1]}` } },
        visualMap: { min: 0, max: 20, type: 'piecewise', orient: 'horizontal', left: 'center', bottom: 0, inRange: { color: [ctx.theme.border, ctx.theme.palette[0] ?? ctx.theme.primary] }, textStyle: { color: ctx.theme.muted } },
        calendar: { top: 30, left: 40, right: 16, cellSize: ['auto', 15], range: String(year), itemStyle: { borderWidth: 2, borderColor: ctx.theme.background, color: 'transparent' }, splitLine: { show: false }, yearLabel: { show: false }, dayLabel: { color: ctx.theme.muted, firstDay: 1 }, monthLabel: { color: ctx.theme.muted } },
        series: [{ type: 'heatmap', coordinateSystem: 'calendar', data }],
      }
    },
  },
  {
    slug: 'geographic',
    title: 'Geographic',
    description: 'Choropleth world map from bundled Natural Earth data (works offline). Values are synthetic.',
    needsWorldMap: true,
    datasets: [
      { id: 'adoption', label: 'App adoption index (synthetic)' },
      { id: 'users', label: 'Active users, thousands (synthetic)' },
    ],
    controls: [{ id: 'roam', label: 'Pan and zoom', type: 'switch', default: true }, { id: 'min', label: 'Minimum value', type: 'slider', min: 0, max: 80, step: 5, default: 0 }],
    build: (ctx) => ({
      tooltip: { trigger: 'item', formatter: (p: unknown) => { const x = p as { name: string; value: number }; return `${x.name}: ${Number.isFinite(x.value) ? x.value : 'n/a'}` } },
      visualMap: {
        min: num(ctx.values.min, 0),
        max: ctx.dataset === 'adoption' ? 100 : 500,
        calculable: true,
        orient: 'horizontal',
        left: 'center',
        bottom: 0,
        inRange: { color: [ctx.theme.border, ctx.theme.palette[1] ?? ctx.theme.primary, ctx.theme.palette[0] ?? ctx.theme.primary] },
        textStyle: { color: ctx.theme.muted },
      },
      series: [
        {
          type: 'map',
          map: 'world',
          roam: bool(ctx.values.roam),
          top: 8,
          bottom: 48,
          left: 8,
          right: 8,
          itemStyle: { borderColor: ctx.theme.background, areaColor: ctx.theme.border },
          emphasis: { label: { show: false }, itemStyle: { areaColor: ctx.theme.primary } },
          select: { disabled: true },
          data: worldCountryNames().map((name) => ({ name, value: countryMetric(name, ctx.dataset) })),
        },
      ],
    }),
  },
]

export function findChartDemo(slug: string): ChartDemo | undefined {
  return CHART_DEMOS.find((d) => d.slug === slug)
}
