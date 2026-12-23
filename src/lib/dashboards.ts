import { CHARTS, chartInfo, type ChartId } from '@/config/charts'
import { PERIODS, type PeriodId } from '@/lib/period'

/**
 * Custom dashboards: what they hold, how they are read back from storage and how their items are
 * laid out. Pure functions; `stores/dashboards.ts` keeps the state.
 */
export const DASHBOARDS_STORAGE_KEY = 'cuneva:dashboards'
export const MAX_DASHBOARDS = 10
export const MAX_ITEMS = 30
export const MAX_NAME = 60

/** Dashboard items that are not charts. */
export const PANELS = [
  { id: 'figures', title: 'Key figures', summary: 'To budget, net worth, income and spending this month.', wide: true },
  { id: 'budget', title: 'Budget this month', summary: 'Spent against your budget, and categories running out.', wide: false },
  { id: 'upcoming', title: 'Upcoming', summary: 'Scheduled items due in the next 14 days.', wide: false },
  { id: 'recent', title: 'Recent transactions', summary: 'The latest six transactions.', wide: true },
] as const
export type PanelId = (typeof PANELS)[number]['id']
export type ItemKind = PanelId | ChartId

export interface DashboardItem {
  id: string
  kind: ItemKind
  /** Empty: the usual title. */
  title: string
  period: PeriodId
  /** Only this account; empty for all. The ID is kept, never the name. */
  account: string
  /** Spans both columns on a tablet. */
  wide: boolean
  /** The flow chart by category instead of by group. */
  detail: boolean
}

export interface Dashboard {
  id: string
  name: string
  items: DashboardItem[]
}

export interface DashboardsState {
  version: 1
  /** The dashboard shown last. */
  active: string
  dashboards: Dashboard[]
}

export function isChart(kind: ItemKind): kind is ChartId {
  return CHARTS.some((c) => c.id === kind)
}

/** Title, summary and which settings an item takes. */
export function kindInfo(kind: ItemKind): { title: string; summary: string; wide: boolean; period: boolean; account: boolean } {
  if (isChart(kind)) return chartInfo(kind)
  return { ...PANELS.find((p) => p.id === kind)!, period: false, account: false }
}

export function newId(): string {
  return crypto.randomUUID()
}

export function newItem(kind: ItemKind, options: Partial<Omit<DashboardItem, 'id' | 'kind'>> = {}): DashboardItem {
  const info = kindInfo(kind)
  return {
    id: newId(),
    kind,
    title: options.title ?? '',
    period: options.period ?? '6m',
    account: info.account ? (options.account ?? '') : '',
    wide: options.wide ?? info.wide,
    detail: options.detail ?? false,
  }
}

/** The dashboard a new user starts with. */
export function overviewItems(): DashboardItem[] {
  return [newItem('figures'), newItem('month-to-date'), newItem('report-spending', { period: 'month' }), newItem('budget'), newItem('upcoming'), newItem('recent')]
}

export function defaultDashboards(): DashboardsState {
  return { version: 1, active: 'overview', dashboards: [{ id: 'overview', name: 'Overview', items: overviewItems() }] }
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)
const text = (v: unknown, fallback = '') => (typeof v === 'string' ? v.trim().slice(0, MAX_NAME) : fallback)

function readItem(raw: unknown): DashboardItem | null {
  if (!isObject(raw)) return null
  const known = isChart(raw.kind as ItemKind) || PANELS.some((p) => p.id === raw.kind)
  if (!known) return null
  const item = newItem(raw.kind as ItemKind, {
    title: text(raw.title),
    period: PERIODS.some((p) => p.id === raw.period) ? (raw.period as PeriodId) : undefined,
    account: typeof raw.account === 'string' ? raw.account : undefined,
    wide: typeof raw.wide === 'boolean' ? raw.wide : undefined,
    detail: raw.detail === true,
  })
  return typeof raw.id === 'string' && raw.id ? { ...item, id: raw.id } : item
}

/** Entries with an ID seen before get a new one, so every item can be told apart. */
function uniqueIds<T extends { id: string }>(list: T[]): T[] {
  const seen = new Set<string>()
  return list.map((x) => {
    const out = seen.has(x.id) ? { ...x, id: newId() } : x
    seen.add(out.id)
    return out
  })
}

/**
 * Read saved dashboards. An item this version does not know (damaged, or from a newer version)
 * is left out and the rest is kept; with no readable dashboard the default comes back.
 */
export function sanitizeDashboards(raw: unknown): DashboardsState {
  const list = isObject(raw) && Array.isArray(raw.dashboards) ? raw.dashboards : []
  const dashboards = uniqueIds(
    list
      .filter((d): d is Record<string, unknown> => isObject(d) && Array.isArray(d.items))
      .slice(0, MAX_DASHBOARDS)
      .map((d) => ({
        id: typeof d.id === 'string' && d.id ? d.id : newId(),
        name: text(d.name) || 'Dashboard',
        items: uniqueIds((d.items as unknown[]).map(readItem).filter((i) => i !== null).slice(0, MAX_ITEMS)),
      })),
  )
  if (!dashboards.length) return defaultDashboards()
  const active = isObject(raw) ? raw.active : undefined
  return { version: 1, active: dashboards.some((d) => d.id === active) ? (active as string) : dashboards[0]!.id, dashboards }
}

/**
 * Which items span both columns: the wide ones, and a half-width item that would sit alone in
 * its row because a wide one or the end comes next.
 */
export function fillRows(wide: boolean[]): boolean[] {
  const out: boolean[] = []
  let open = false // a half-width item is waiting for a neighbour
  wide.forEach((w, i) => {
    if (w) {
      if (open) out[i - 1] = true
      open = false
    } else open = !open
    out.push(w)
  })
  if (open) out[out.length - 1] = true
  return out
}

/** The list with the entry at `index` moved by `by` places; unchanged when that is outside it. */
export function moved<T>(list: T[], index: number, by: number): T[] {
  const to = index + by
  if (index < 0 || to < 0 || to >= list.length) return list
  const out = [...list]
  out.splice(to, 0, ...out.splice(index, 1))
  return out
}
