import { ref } from 'vue'
import type { AlertSettings } from '@/config/settings'
import { isTauri } from '@/composables/usePlatform'
import { addDaysIso, daysBetween } from '@/lib/recurrence'
import type { Occurrence } from '@/services/ledger'

/**
 * Local alerts for schedules (PROJECT_SHEET §4, Phase 6): a bill due in N days and an overdue
 * scheduled item. Never email or webhooks; nothing leaves the phone.
 *
 * The plan is made in the app, after each unlock and after any schedule change, then handed to
 * Android as alarms: all of Cuneva's alerts are cancelled and set again. Android shows them
 * even when the app is closed. They are inexact alarms allowed in power-saving mode (no
 * exact-alarm permission): Android may deliver an alert for 09:00 up to an hour later.
 * After the phone restarts the alerts are gone until Cuneva is opened again: the plugin's own
 * restore (2.8.1) saves nothing usable, so its boot receiver has nothing to set again.
 *
 * - Alerts cover the next {@link HORIZON_DAYS} days. A last alert at the end of that time says the
 *   app has not been opened, so alerts never stop silently.
 * - By default an alert says only how many items are due, with no names or amounts: alerts can
 *   show on the lock screen and can be read by other apps that read notifications (D20).
 * - "Overdue" is not raised for auto-post schedules: they post when the app is next opened.
 */

export const HORIZON_DAYS = 14
/** Local time of day alerts go off. */
export const ALERT_HOUR = 9

export const CHANNEL_BILLS = 'bills-due'
export const CHANNEL_OVERDUE = 'overdue'

const ID_BILL = 1_000_000
const ID_OVERDUE = 2_000_000
const ID_REMINDER = 3_000_000

export interface PlannedAlert {
  id: number
  channelId: typeof CHANNEL_BILLS | typeof CHANNEL_OVERDUE
  /** Local date and time it goes off. */
  at: Date
  title: string
  body: string
}

/** 09:00 on `date` in the phone's own time zone (right across daylight-saving changes). */
export function alertTime(date: string, hour = ALERT_HOUR): Date {
  return new Date(+date.slice(0, 4), +date.slice(5, 7) - 1, +date.slice(8, 10), hour, 0, 0, 0)
}

function dayIndex(date: string): number {
  return daysBetween('1970-01-01', date)
}

function inDays(days: number): string {
  if (days === 0) return 'today'
  if (days === 1) return 'tomorrow'
  return `in ${days} days`
}

/**
 * The alerts for these dates. `items` comes from `scheduleUpcoming(today, HORIZON_DAYS + N)`;
 * `now` is the current time; `describe` gives "Rent ₹25,000.00" for an item (details only).
 */
export function planAlerts(
  items: Occurrence[],
  today: string,
  now: Date,
  settings: AlertSettings,
  describe: (o: Occurrence) => string,
): PlannedAlert[] {
  const out: PlannedAlert[] = []
  const lastDay = addDaysIso(today, HORIZON_DAYS) ?? today
  const usable = (day: string) => day >= today && day <= lastDay && alertTime(day) > now
  // Only money going out is a bill.
  const outgoing = items.filter((o) => o.amount < 0)
  const byDay = (list: { day: string; item: Occurrence }[]) => {
    const map = new Map<string, Occurrence[]>()
    for (const { day, item } of list) map.set(day, [...(map.get(day) ?? []), item])
    return [...map].sort(([a], [b]) => a.localeCompare(b))
  }
  const detail = (group: Occurrence[]) => {
    const first = describe(group[0]!)
    return group.length === 1 ? first : `${first} and ${group.length - 1} more`
  }

  if (settings.billDue) {
    const n = settings.billDueDays
    const list = outgoing.filter((o) => !o.overdue).map((item) => ({ day: addDaysIso(item.dueDate, -n) ?? item.dueDate, item }))
    for (const [day, group] of byDay(list)) {
      if (!usable(day)) continue
      const count = group.length
      out.push({
        id: ID_BILL + dayIndex(day),
        channelId: CHANNEL_BILLS,
        at: alertTime(day),
        title: count === 1 ? `A bill is due ${inDays(n)}` : `${count} bills are due ${inDays(n)}`,
        body: settings.showDetails ? `${detail(group)}.` : 'Open Cuneva to see them.',
      })
    }
  }

  if (settings.overdue) {
    const list = outgoing.filter((o) => !o.overdue && !o.autoPost).map((item) => ({ day: addDaysIso(item.dueDate, 1) ?? item.dueDate, item }))
    for (const [day, group] of byDay(list)) {
      if (!usable(day)) continue
      const count = group.length
      out.push({
        id: ID_OVERDUE + dayIndex(day),
        channelId: CHANNEL_OVERDUE,
        at: alertTime(day),
        title: count === 1 ? 'A scheduled item is overdue' : `${count} scheduled items are overdue`,
        body: settings.showDetails ? `${detail(group)}: post or skip it in Cuneva.` : 'Post or skip it in Cuneva.',
      })
    }
  }

  if ((settings.billDue || settings.overdue) && items.length) {
    out.push({
      id: ID_REMINDER,
      channelId: CHANNEL_OVERDUE,
      at: alertTime(lastDay),
      title: `You haven't opened Cuneva for ${HORIZON_DAYS} days`,
      body: 'Scheduled items may be due. Open Cuneva to keep your alerts going.',
    })
  }
  return out
}

// ----------------------------------------------------------------------------- native

export type AlertPermission = 'granted' | 'denied' | 'prompt' | 'unavailable'

type Plugin = typeof import('@tauri-apps/plugin-notification')
let plugin: Promise<Plugin> | null = null
const load = () => (plugin ??= import('@tauri-apps/plugin-notification'))

/** Whether alerts may be shown. `unavailable` in a plain browser. */
export async function alertPermission(): Promise<AlertPermission> {
  if (!isTauri()) return 'unavailable'
  const n = await load()
  return (await n.isPermissionGranted()) ? 'granted' : 'prompt'
}

/** Bumped when the user allows notifications, so the alerts are set at once (not at the next unlock). */
export const alertPermissionGranted = ref(0)

/** Ask Android for the notification permission (Android 13+). Call it from a user action. */
export async function requestAlertPermission(): Promise<AlertPermission> {
  if (!isTauri()) return 'unavailable'
  const n = await load()
  const answer = await n.requestPermission()
  if (answer === 'granted') alertPermissionGranted.value++
  return answer === 'granted' ? 'granted' : answer === 'denied' ? 'denied' : 'prompt'
}

/** Channels the user switched off in Android's settings. */
export async function blockedChannels(): Promise<string[]> {
  if (!isTauri()) return []
  try {
    const n = await load()
    return (await n.channels()).filter((c) => c.importance === n.Importance.None).map((c) => c.id)
  } catch {
    return []
  }
}

let channelsMade = false

async function ensureChannels(n: Plugin): Promise<void> {
  if (channelsMade) return
  await n.createChannel({ id: CHANNEL_BILLS, name: 'Bills due', description: 'A scheduled bill is due soon', importance: n.Importance.Default, visibility: n.Visibility.Private })
  await n.createChannel({ id: CHANNEL_OVERDUE, name: 'Overdue', description: 'A scheduled item was not posted by its due date', importance: n.Importance.Default, visibility: n.Visibility.Private })
  channelsMade = true
}

/**
 * Replace every pending Cuneva alert with `alerts`. Does nothing without the permission or in a
 * plain browser. Returns how many were set.
 *
 * Uses the plugin's Android `batch` command, not `sendNotification`: `batch` also saves the alerts,
 * so the plugin's boot receiver sets them again after the phone restarts (`sendNotification`
 * schedules them but saves nothing, and a restart would drop them). `cancelAll` cancels the
 * saved ones and removes them from that store.
 */
export async function setAlerts(alerts: PlannedAlert[]): Promise<number> {
  if (!isTauri()) return 0
  const n = await load()
  if (!(await n.isPermissionGranted())) return 0
  await ensureChannels(n)
  await n.cancelAll()
  if (!alerts.length) return 0
  const { invoke } = await import('@tauri-apps/api/core')
  await invoke('plugin:notification|batch', {
    notifications: alerts.map((a) => ({
      id: a.id,
      channelId: a.channelId,
      title: a.title,
      body: a.body,
      autoCancel: true,
      visibility: n.Visibility.Private,
      schedule: n.Schedule.at(a.at, false, true),
    })),
  })
  return alerts.length
}
