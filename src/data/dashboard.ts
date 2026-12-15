import { createRng } from '@/lib/random'

export interface DailyMetric {
  date: Date
  revenue: number
  orders: number
  users: number
  sessions: number
  returning: number
}

export const DASHBOARD_HISTORY_DAYS = 730

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate())

/**
 * Two years of deterministic daily metrics ending on `today`. Values depend
 * only on the day index from the end, so a given day always shows the same numbers.
 */
export function dailyMetrics(today = new Date()): DailyMetric[] {
  const end = startOfDay(today)
  const rng = createRng(20260101)
  const rows: DailyMetric[] = []
  for (let i = DASHBOARD_HISTORY_DAYS - 1; i >= 0; i--) {
    const date = new Date(end.getFullYear(), end.getMonth(), end.getDate() - i)
    const growth = 1 + (DASHBOARD_HISTORY_DAYS - i) / DASHBOARD_HISTORY_DAYS
    const weekday = date.getDay()
    const weekly = weekday === 0 || weekday === 6 ? 0.72 : 1
    const seasonal = 1 + 0.15 * Math.sin((date.getMonth() / 12) * Math.PI * 2)
    const noise = () => 0.85 + rng.next() * 0.3
    const users = Math.round(820 * growth * weekly * seasonal * noise())
    const orders = Math.round(users * 0.085 * noise())
    rows.push({
      date,
      users,
      orders,
      revenue: Math.round(orders * 64 * noise()),
      sessions: Math.round(users * 1.9 * noise()),
      returning: Math.round(users * 0.42 * noise()),
    })
  }
  return rows
}

export interface DateRange {
  start: Date
  end: Date
}

/** Inclusive filter by calendar day. */
export function inRange(rows: DailyMetric[], range: DateRange): DailyMetric[] {
  const s = startOfDay(range.start).getTime()
  const e = startOfDay(range.end).getTime()
  return rows.filter((r) => r.date.getTime() >= s && r.date.getTime() <= e)
}

/** The equally long period immediately before `range`, for deltas. */
export function previousRange(range: DateRange): DateRange {
  const days = Math.round((startOfDay(range.end).getTime() - startOfDay(range.start).getTime()) / 86_400_000) + 1
  const end = new Date(range.start.getFullYear(), range.start.getMonth(), range.start.getDate() - 1)
  const start = new Date(end.getFullYear(), end.getMonth(), end.getDate() - days + 1)
  return { start, end }
}

export function sum<K extends keyof Omit<DailyMetric, 'date'>>(rows: DailyMetric[], key: K): number {
  return rows.reduce((total, r) => total + r[key], 0)
}

export function delta(current: number, previous: number): number {
  return previous === 0 ? 0 : (current - previous) / previous
}

/** Aggregate daily rows into at most ~60 buckets (day, week or month). */
export function bucketize(rows: DailyMetric[]): { label: Date; revenue: number; orders: number; users: number; sessions: number; returning: number }[] {
  const size = rows.length <= 62 ? 1 : rows.length <= 190 ? 7 : 30
  const out: ReturnType<typeof bucketize> = []
  for (let i = 0; i < rows.length; i += size) {
    const chunk = rows.slice(i, i + size)
    out.push({
      label: chunk[0]!.date,
      revenue: sum(chunk, 'revenue'),
      orders: sum(chunk, 'orders'),
      users: sum(chunk, 'users'),
      sessions: sum(chunk, 'sessions'),
      returning: sum(chunk, 'returning'),
    })
  }
  return out
}

export type TransactionStatus = 'paid' | 'pending' | 'refunded' | 'failed'
export interface Transaction {
  id: string
  customer: string
  email: string
  plan: string
  amount: number
  status: TransactionStatus
  date: Date
}

const FIRST = ['Olivia', 'Liam', 'Aisha', 'Noah', 'Mei', 'Lucas', 'Sofia', 'Arjun', 'Emma', 'Kenji', 'Zara', 'Mateo', 'Priya', 'Ethan', 'Nora', 'Omar']
const LAST = ['Martin', 'Okafor', 'Kim', 'Rossi', 'Novak', 'Silva', 'Haddad', 'Iyer', 'Larsen', 'Tanaka', 'Dubois', 'Walsh']

export function demoPerson(seed: number) {
  const rng = createRng(seed)
  const first = rng.pick(FIRST)
  const last = rng.pick(LAST)
  return { name: `${first} ${last}`, email: `${first}.${last}@example.com`.toLowerCase(), initials: `${first[0]}${last[0]}` }
}

export function recentTransactions(today = new Date(), count = 8): Transaction[] {
  const rng = createRng(777)
  const statuses: TransactionStatus[] = ['paid', 'paid', 'paid', 'pending', 'refunded', 'paid', 'failed', 'paid']
  return Array.from({ length: count }, (_, i) => {
    const person = demoPerson(1000 + i)
    return {
      id: `TX-${(48210 + i * 37).toString()}`,
      customer: person.name,
      email: person.email,
      plan: rng.pick(['Starter', 'Pro', 'Team', 'Enterprise']),
      amount: rng.pick([19, 49, 99, 249, 499, 1200]),
      status: statuses[i % statuses.length]!,
      date: new Date(today.getTime() - (i * 97 + rng.int(5, 60)) * 60_000),
    }
  })
}

export interface Activity {
  id: string
  actor: string
  initials: string
  action: string
  target: string
  date: Date
}

export function recentActivities(today = new Date()): Activity[] {
  const items: [string, string][] = [
    ['deployed', 'web-app v2.4.1 to production'],
    ['opened pull request', '#482 Improve table virtualization'],
    ['commented on', 'Q3 roadmap'],
    ['closed issue', '#477 Sidebar flickers on resize'],
    ['invited', '3 members to Design'],
    ['updated', 'billing plan to Team'],
  ]
  return items.map(([action, target], i) => {
    const p = demoPerson(2000 + i)
    return { id: `a${i}`, actor: p.name, initials: p.initials, action, target, date: new Date(today.getTime() - (i * 53 + 7) * 60_000) }
  })
}

export const TRAFFIC_SOURCES = [
  { key: 'organic', label: 'Organic', share: 38 },
  { key: 'direct', label: 'Direct', share: 24 },
  { key: 'referral', label: 'Referral', share: 16 },
  { key: 'social', label: 'Social', share: 13 },
  { key: 'email', label: 'Email', share: 9 },
] as const

export type RangePreset = '7d' | '30d' | '90d' | '12m' | 'custom'

/** The last `days` calendar days ending today (inclusive). */
export function presetRange(days: number, now = new Date()): DateRange {
  const end = new Date(now.getFullYear(), now.getMonth(), now.getDate())
  return { start: new Date(end.getFullYear(), end.getMonth(), end.getDate() - days + 1), end }
}
