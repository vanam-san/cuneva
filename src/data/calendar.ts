import { createRng } from '@/lib/random'

export type EventCategory = 'work' | 'personal' | 'meeting' | 'travel'
export const EVENT_CATEGORIES: { id: EventCategory; label: string; color: string }[] = [
  { id: 'work', label: 'Work', color: 'var(--chart-1)' },
  { id: 'meeting', label: 'Meeting', color: 'var(--chart-2)' },
  { id: 'personal', label: 'Personal', color: 'var(--chart-3)' },
  { id: 'travel', label: 'Travel', color: 'var(--chart-4)' },
]

export interface CalendarEvent {
  id: string
  title: string
  /** ISO date-time, or YYYY-MM-DD when allDay. */
  start: string
  end: string
  allDay: boolean
  category: EventCategory
  notes?: string
}

const TITLES: Record<EventCategory, string[]> = {
  work: ['Sprint planning', 'Code review', 'Release prep', 'Write docs', 'Design QA'],
  meeting: ['1:1 with Jordan', 'Team sync', 'Client call', 'Retro', 'All hands'],
  personal: ['Gym', 'Dentist', 'Dinner with friends', 'Yoga', 'Groceries'],
  travel: ['Flight to Berlin', 'Conference day', 'Train to Lyon', 'Hotel check-in'],
}

const pad = (n: number) => String(n).padStart(2, '0')
export const isoDate = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
const isoLocal = (d: Date) => `${isoDate(d)}T${pad(d.getHours())}:${pad(d.getMinutes())}:00`

/** About 40 deterministic events spread over the month around `today`. */
export function demoEvents(today = new Date()): CalendarEvent[] {
  const rng = createRng(9001)
  const base = new Date(today.getFullYear(), today.getMonth(), today.getDate())
  return Array.from({ length: 40 }, (_, i) => {
    const category = rng.pick(EVENT_CATEGORIES).id
    const day = new Date(base)
    day.setDate(base.getDate() + rng.int(-20, 25))
    const allDay = category === 'travel' ? rng.bool(0.6) : rng.bool(0.1)
    if (allDay) {
      const end = new Date(day)
      end.setDate(day.getDate() + rng.int(1, 3))
      return { id: `e${i + 1}`, title: rng.pick(TITLES[category]), start: isoDate(day), end: isoDate(end), allDay, category }
    }
    const start = new Date(day)
    start.setHours(rng.int(8, 17), rng.pick([0, 30]))
    const end = new Date(start.getTime() + rng.pick([30, 60, 90, 120]) * 60_000)
    return { id: `e${i + 1}`, title: rng.pick(TITLES[category]), start: isoLocal(start), end: isoLocal(end), allDay, category }
  })
}

export function upsertEvent(events: CalendarEvent[], event: CalendarEvent): CalendarEvent[] {
  const i = events.findIndex((e) => e.id === event.id)
  if (i === -1) return [...events, event]
  return events.map((e) => (e.id === event.id ? event : e))
}

export function removeEvent(events: CalendarEvent[], id: string): CalendarEvent[] {
  return events.filter((e) => e.id !== id)
}

export function filterEvents(events: CalendarEvent[], categories: EventCategory[], query = ''): CalendarEvent[] {
  const q = query.trim().toLowerCase()
  return events.filter((e) => categories.includes(e.category) && (!q || e.title.toLowerCase().includes(q)))
}

export function isCalendarEventList(raw: unknown): raw is CalendarEvent[] {
  return Array.isArray(raw) && raw.every((e) => e && typeof e.id === 'string' && typeof e.title === 'string' && typeof e.start === 'string' && EVENT_CATEGORIES.some((c) => c.id === e.category))
}

export const newEventId = () => `e${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`
