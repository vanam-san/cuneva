import { todayIso } from '@/lib/register'

/** The periods charts are drawn for. A saved dashboard item keeps the name, so it moves on with the date. */
export const PERIODS = [
  { id: 'month', label: 'This month' },
  { id: '3m', label: 'Last 3 months' },
  { id: '6m', label: 'Last 6 months' },
  { id: '12m', label: 'Last 12 months' },
  { id: 'ytd', label: 'This year' },
] as const
export type PeriodId = (typeof PERIODS)[number]['id']

export function periodLabel(id: PeriodId): string {
  return PERIODS.find((p) => p.id === id)!.label
}

/** First and last date of a period ending today. "Last n months" counts the current month as one of them. */
export function periodRange(id: PeriodId, today = todayIso()): { from: string; to: string } {
  const [y, m] = today.split('-').map(Number) as [number, number]
  if (id === 'ytd') return { from: `${today.slice(0, 4)}-01-01`, to: today }
  const months = id === 'month' ? 1 : Number.parseInt(id, 10)
  return { from: new Date(Date.UTC(y, m - months, 1)).toISOString().slice(0, 10), to: today }
}
