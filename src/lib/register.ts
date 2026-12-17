import { parseMinor } from '@/lib/money'
import type { Transaction } from '@/services/ledger'

/**
 * Pure helpers for the transaction register: date periods for the day, week and month views,
 * grouping rows under day headings for the virtual list, the amount pad, and amount input.
 * Dates are `YYYY-MM-DD` strings handled in UTC, so no time zone can shift a day.
 */

export type RegisterView = 'all' | 'day' | 'week' | 'month'

export const VIEW_LABEL: Record<RegisterView, string> = { all: 'All', day: 'Day', week: 'Week', month: 'Month' }

function parse(date: string): Date {
  return new Date(`${date}T00:00:00Z`)
}

function iso(d: Date): string {
  return d.toISOString().slice(0, 10)
}

export function todayIso(now = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

export function addDays(date: string, days: number): string {
  const d = parse(date)
  d.setUTCDate(d.getUTCDate() + days)
  return iso(d)
}

/** The Monday of the week containing `date` (weeks run Monday to Sunday, ISO 8601). */
export function weekStart(date: string): string {
  const day = parse(date).getUTCDay() // 0 = Sunday
  return addDays(date, -((day + 6) % 7))
}

export interface Period {
  from: string
  to: string
}

/** The dates the view shows around `anchor`. */
export function periodOf(view: Exclude<RegisterView, 'all'>, anchor: string): Period {
  if (view === 'day') return { from: anchor, to: anchor }
  if (view === 'week') {
    const from = weekStart(anchor)
    return { from, to: addDays(from, 6) }
  }
  const d = parse(anchor)
  const from = iso(new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), 1)))
  const to = iso(new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 1, 0)))
  return { from, to }
}

/** Move the anchor one period back (-1) or forward (+1). A month step keeps a valid day. */
export function shiftPeriod(view: Exclude<RegisterView, 'all'>, anchor: string, step: number): string {
  if (view === 'day') return addDays(anchor, step)
  if (view === 'week') return addDays(anchor, 7 * step)
  const d = parse(anchor)
  const first = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + step, 1))
  const last = new Date(Date.UTC(first.getUTCFullYear(), first.getUTCMonth() + 1, 0)).getUTCDate()
  first.setUTCDate(Math.min(d.getUTCDate(), last))
  return iso(first)
}

export function periodLabel(view: Exclude<RegisterView, 'all'>, anchor: string, locale = 'en-IN'): string {
  const { from, to } = periodOf(view, anchor)
  const fmt = (date: string, opts: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(locale, { timeZone: 'UTC', ...opts }).format(parse(date))
  if (view === 'day') return fmt(from, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })
  if (view === 'month') return fmt(from, { month: 'long', year: 'numeric' })
  return `${fmt(from, { day: 'numeric', month: 'short' })} – ${fmt(to, { day: 'numeric', month: 'short', year: 'numeric' })}`
}

export function dayLabel(date: string, today: string, locale = 'en-IN'): string {
  if (date === today) return 'Today'
  if (date === addDays(today, -1)) return 'Yesterday'
  const sameYear = date.slice(0, 4) === today.slice(0, 4)
  return new Intl.DateTimeFormat(locale, {
    timeZone: 'UTC',
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    year: sameYear ? undefined : 'numeric',
  }).format(parse(date))
}

export type RegisterItem =
  | { kind: 'day'; key: string; date: string; count: number }
  | { kind: 'row'; key: string; tx: Transaction }

/** Rows (newest first) with a heading before each new date, for the virtual list. */
export function groupByDay(rows: readonly Transaction[]): RegisterItem[] {
  const items: RegisterItem[] = []
  let heading: Extract<RegisterItem, { kind: 'day' }> | null = null
  for (const tx of rows) {
    if (!heading || heading.date !== tx.date) {
      heading = { kind: 'day', key: `d:${tx.date}`, date: tx.date, count: 0 }
      items.push(heading)
    }
    heading.count++
    items.push({ kind: 'row', key: tx.id, tx })
  }
  return items
}

// ----------------------------------------------------------------------------- amount pad

export type PadKey = '0' | '1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9' | '00' | '.' | 'back' | 'clear'

/** Most whole digits the pad accepts (13 keeps every amount far inside the exact range). */
export const PAD_MAX_WHOLE = 13

/** The pad's text after one key press. Invalid presses leave it unchanged. */
export function padPress(entry: string, key: PadKey, decimals: number): string {
  if (key === 'clear') return ''
  if (key === 'back') return entry.slice(0, -1)
  const [whole = '', fraction] = entry.split('.')
  if (key === '.') {
    if (decimals === 0 || fraction !== undefined) return entry
    return `${whole || '0'}.`
  }
  if (fraction !== undefined) {
    const room = decimals - fraction.length
    return room > 0 ? entry + key.slice(0, room) : entry
  }
  if (whole === '0' || whole === '') {
    const digits = key.replace(/^0+/, '')
    return digits || (whole === '' ? '0' : entry)
  }
  const next = whole + key
  return next.length > PAD_MAX_WHOLE ? entry : next
}

/** The pad's text as minor units (0 when empty). */
export function padToMinor(entry: string, decimals: number): number {
  if (!entry || entry === '.') return 0
  return parseMinor(entry.endsWith('.') ? entry.slice(0, -1) : entry, decimals)
}

/** Minor units as pad text, without trailing zeros in the fraction (for editing). */
export function minorToPad(minor: number, decimals: number): string {
  const digits = Math.abs(minor).toString().padStart(decimals + 1, '0')
  if (decimals === 0) return digits === '0' ? '' : digits
  const whole = digits.slice(0, -decimals)
  const fraction = digits.slice(-decimals).replace(/0+$/, '')
  if (whole === '0' && !fraction) return ''
  return fraction ? `${whole}.${fraction}` : whole
}

/**
 * Typed amount text as minor units. Accepts grouping (`1,234.50`, `1.234,50`, `1 234,50`,
 * `1'234.50`): the last `.` or `,` is the decimal mark when at most `decimals` digits follow it;
 * every other separator is grouping. A leading `-` or `+` keeps its sign.
 */
export function parseAmountInput(text: string, decimals: number): number {
  let t = text.trim().replace(/[\s\u00a0\u202f']/g, '')
  let sign = ''
  if (/^[+-]/.test(t)) {
    sign = t[0] === '-' ? '-' : ''
    t = t.slice(1)
  }
  if (!t || !/^[\d.,]+$/.test(t)) throw new Error(`“${text}” is not a valid amount`)
  const last = Math.max(t.lastIndexOf('.'), t.lastIndexOf(','))
  let whole = t
  let fraction = ''
  if (last >= 0) {
    const after = t.slice(last + 1)
    if (after.length <= decimals && decimals > 0) {
      whole = t.slice(0, last)
      fraction = after
    }
  }
  whole = whole.replace(/[.,]/g, '')
  return parseMinor(`${sign}${whole || '0'}${fraction ? `.${fraction}` : ''}`, decimals)
}
