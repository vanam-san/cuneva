import type { Frequency, WeekendShift } from '@/services/ledger'

/**
 * The dates of a recurring schedule: a copy of `src-tauri/src/services/recurrence.rs` for the
 * schedule editor (next dates, "for N payments") and the browser preview. The Rust code is the
 * source of truth; both run the shared cases in `src-tauri/tests/fixtures/rules-schedules-cases.json`.
 *
 * Every date is the k-th step from the start, so a schedule on the 31st stays on the 31st
 * (Jan 31, Feb 28, Mar 31). Dates are `YYYY-MM-DD` handled as day numbers in UTC, so no time
 * zone can shift a day.
 */

const MAX_YEAR = 2999

function dayNumber(date: string): number {
  return Date.UTC(+date.slice(0, 4), +date.slice(5, 7) - 1, +date.slice(8, 10)) / 86_400_000
}

function fromDayNumber(n: number): string | null {
  const iso = new Date(n * 86_400_000).toISOString().slice(0, 10)
  return +iso.slice(0, 4) > MAX_YEAR || +iso.slice(0, 4) < 1900 ? null : iso
}

export function daysInMonth(year: number, month: number): number {
  return new Date(Date.UTC(year, month, 0)).getUTCDate()
}

/** `day` of the month, or its last day when the month is shorter. */
function clamped(year: number, month: number, day: number): string | null {
  if (year > MAX_YEAR || year < 1900) return null
  const d = Math.min(Math.max(day, 1), daysInMonth(year, month))
  return `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(d).padStart(2, '0')}`
}

export function addDaysIso(date: string, days: number): string | null {
  return fromDayNumber(dayNumber(date) + days)
}

/** Whole days from `a` to `b`. */
export function daysBetween(a: string, b: string): number {
  return dayNumber(b) - dayNumber(a)
}

/** 0 = Monday … 6 = Sunday. */
export function weekday(date: string): number {
  return (new Date(dayNumber(date) * 86_400_000).getUTCDay() + 6) % 7
}

export class Recurrence {
  private readonly interval: number

  constructor(
    private readonly frequency: Frequency,
    private readonly start: string,
    private readonly end: string | null = null,
  ) {
    this.interval = Math.max(1, frequency.interval)
  }

  private dayOf(year: number, month: number): string | null {
    const md = this.frequency.monthDay
    const day = md === -1 ? 31 : md != null ? Math.abs(md) : +this.start.slice(8, 10)
    return clamped(year, month, day)
  }

  private nominal(k: number): string | null {
    const y = +this.start.slice(0, 4)
    const m = +this.start.slice(5, 7)
    switch (this.frequency.unit) {
      case 'day':
        return addDaysIso(this.start, k * this.interval)
      case 'week':
        return addDaysIso(this.start, 7 * k * this.interval)
      case 'month': {
        const index = y * 12 + (m - 1) + k * this.interval
        return this.dayOf(Math.floor(index / 12), (index % 12) + 1)
      }
      case 'year':
        return this.dayOf(y + k * this.interval, m)
    }
  }

  private estimate(from: string): number {
    const months = (d: string) => +d.slice(0, 4) * 12 + +d.slice(5, 7) - 1
    let k: number
    switch (this.frequency.unit) {
      case 'day':
        k = Math.trunc(daysBetween(this.start, from) / this.interval)
        break
      case 'week':
        k = Math.trunc(daysBetween(this.start, from) / (7 * this.interval))
        break
      case 'month':
        k = Math.trunc((months(from) - months(this.start)) / this.interval)
        break
      case 'year':
        k = Math.trunc((+from.slice(0, 4) - +this.start.slice(0, 4)) / this.interval)
        break
    }
    return Math.max(k - 1, 0)
  }

  /** The first date on or after `from` (and the start), or null once the series has ended. */
  firstOnOrAfter(from: string): string | null {
    const target = from > this.start ? from : this.start
    for (let k = this.estimate(target); ; k++) {
      const date = this.nominal(k)
      if (date === null) return null
      if (date >= target) return this.end === null || date <= this.end ? date : null
    }
  }

  nextAfter(date: string): string | null {
    const next = addDaysIso(date, 1)
    return next === null ? null : this.firstOnOrAfter(next)
  }

  /** The day a date is due: moved off a weekend when the schedule asks for it. */
  due(nominal: string): string {
    return dueDate(nominal, this.frequency.weekend)
  }

  /** `(nominal, due)` pairs from `next` whose due date is on or before `until`. */
  datesUntil(next: string, until: string, limit: number): { date: string; dueDate: string }[] {
    const out: { date: string; dueDate: string }[] = []
    let current = this.firstOnOrAfter(next)
    while (current !== null && out.length < limit) {
      const dueDate = this.due(current)
      if (dueDate > until) break
      out.push({ date: current, dueDate })
      current = this.nextAfter(current)
    }
    return out
  }

  /** The first `count` dates from the start. */
  first(count: number): string[] {
    const out: string[] = []
    let current = this.firstOnOrAfter(this.start)
    while (current !== null && out.length < count) {
      out.push(current)
      current = this.nextAfter(current)
    }
    return out
  }

  /** The date of the `count`-th payment, for "for N payments" (an end date). */
  nthDate(count: number): string | null {
    const dates = this.first(count)
    return dates.length === count ? (dates[count - 1] ?? null) : null
  }
}

export function dueDate(nominal: string, weekend: WeekendShift | undefined): string {
  const wd = weekday(nominal)
  if (wd < 5 || !weekend) return nominal
  const shift = weekend === 'before' ? (wd === 5 ? -1 : -2) : wd === 5 ? 2 : 1
  return addDaysIso(nominal, shift) ?? nominal
}

/** A short description such as "Monthly on the 31st" or "Every 2 weeks". */
export function describeFrequency(f: Frequency, start: string): string {
  const n = f.interval
  const ordinal = (d: number) => {
    const s = d % 100 >= 11 && d % 100 <= 13 ? 'th' : ({ 1: 'st', 2: 'nd', 3: 'rd' } as Record<number, string>)[d % 10] ?? 'th'
    return `${d}${s}`
  }
  const day = f.monthDay === -1 ? 'the last day' : `the ${ordinal(f.monthDay ?? +start.slice(8, 10))}`
  const base = (() => {
    switch (f.unit) {
      case 'day':
        return n === 1 ? 'Daily' : `Every ${n} days`
      case 'week':
        return n === 1 ? 'Weekly' : `Every ${n} weeks`
      case 'month':
        return `${n === 1 ? 'Monthly' : `Every ${n} months`} on ${day}`
      case 'year': {
        const month = new Date(Date.UTC(2000, +start.slice(5, 7) - 1, 1)).toLocaleString('en', { month: 'long', timeZone: 'UTC' })
        return `${n === 1 ? 'Yearly' : `Every ${n} years`} on ${f.monthDay === -1 ? `the last day of ${month}` : `${month} ${f.monthDay ?? +start.slice(8, 10)}`}`
      }
    }
  })()
  if (f.weekend === 'before') return `${base}, Friday before a weekend`
  if (f.weekend === 'after') return `${base}, Monday after a weekend`
  return base
}
