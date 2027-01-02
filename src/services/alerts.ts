import { ref } from 'vue'
import type { AlertSettings } from '@/config/settings'
import { IS_MOBILE_BUILD, isTauri } from '@/composables/usePlatform'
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
 * After the phone restarts, Cuneva's own boot receiver (BootReceiver.kt, Phase 8) sets them again
 * from the plan saved with `alerts_save_plan`: the plugin's own restore (2.8.1) saves nothing
 * usable.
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
export const CHANNEL_BUDGET = 'budget'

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

/**
 * Whether this build can show alerts: only the Android app, whose scheduler delivers them when
 * Cuneva is closed. On a computer the overdue banner in the app is the reminder (D31).
 */
export function alertsAvailable(): boolean {
  return IS_MOBILE_BUILD && isTauri()
}

export type AlertPermission = 'granted' | 'denied' | 'prompt' | 'unavailable'

type Plugin = typeof import('@tauri-apps/plugin-notification')
let plugin: Promise<Plugin> | null = null
const load = () => (plugin ??= import('@tauri-apps/plugin-notification'))

/** Whether alerts may be shown. `unavailable` on a computer and in a plain browser. */
export async function alertPermission(): Promise<AlertPermission> {
  if (!alertsAvailable()) return 'unavailable'
  const n = await load()
  return (await n.isPermissionGranted()) ? 'granted' : 'prompt'
}

/** Bumped when the user allows notifications, so the alerts are set at once (not at the next unlock). */
export const alertPermissionGranted = ref(0)

/** Ask Android for the notification permission (Android 13+). Call it from a user action. */
export async function requestAlertPermission(): Promise<AlertPermission> {
  if (!alertsAvailable()) return 'unavailable'
  const n = await load()
  const answer = await n.requestPermission()
  if (answer === 'granted') alertPermissionGranted.value++
  return answer === 'granted' ? 'granted' : answer === 'denied' ? 'denied' : 'prompt'
}

/** Channels the user switched off in Android's settings. */
export async function blockedChannels(): Promise<string[]> {
  if (!alertsAvailable()) return []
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
  await n.createChannel({ id: CHANNEL_BUDGET, name: 'Budget', description: 'A budget category is 80% or fully spent', importance: n.Importance.Default, visibility: n.Visibility.Private })
  channelsMade = true
}

/** The plan as saved for Cuneva's boot receiver (`alerts_save_plan`): times in ms since 1970. */
export function planForBoot(alerts: PlannedAlert[]) {
  return alerts.map((a) => ({ id: a.id, channelId: a.channelId, at: a.at.getTime(), title: a.title, body: a.body }))
}

/**
 * Save the alerts for Cuneva's own boot receiver, which sets them again after the phone restarts
 * without the app being opened. A failure is logged and does not stop the alerts themselves.
 */
async function savePlan(alerts: PlannedAlert[]): Promise<void> {
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('alerts_save_plan', { alerts: planForBoot(alerts) })
  } catch (e) {
    console.warn('alert plan not saved', e)
  }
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
  if (!alertsAvailable()) return 0
  const n = await load()
  if (!(await n.isPermissionGranted())) {
    await savePlan([])
    return 0
  }
  await ensureChannels(n)
  await n.cancelAll()
  await savePlan(alerts)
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

// ----------------------------------------------------------------------------- budget (Phase 7)

const ID_BUDGET = 4_000_000
export const BUDGET_LEVELS = [80, 100] as const
export type BudgetLevel = (typeof BUDGET_LEVELS)[number]

/** One category of this month's budget: how much of its money is spent (0.8 = 80%). */
export interface BudgetShare {
  categoryId: string
  share: number
}

export interface BudgetAlert {
  /** `month|category|level`, remembered on this phone so each is shown once. */
  key: string
  id: number
  level: BudgetLevel
  title: string
  body: string
}

/** A stable notification id for a key, so a repeated alert replaces the shown one. */
/** Whether a notification id is a budget alert's (a tap then opens the budget). */
export function isBudgetAlertId(id: number | undefined | null): boolean {
  return id != null && id >= ID_BUDGET && id < ID_BUDGET + 900_000
}

function keyId(key: string): number {
  let h = 0
  for (const c of key) h = (h * 31 + c.charCodeAt(0)) % 900_000
  return ID_BUDGET + h
}

/**
 * The budget alerts to show now: a category that reached 80% or 100% of what it holds this
 * month and was not alerted for that level yet. Reaching 100% straight away shows only the 100%
 * alert. Without details an alert names no category and no amount (D20).
 */
export function planBudgetAlerts(
  month: string,
  shares: BudgetShare[],
  sent: ReadonlySet<string>,
  settings: AlertSettings,
  name: (categoryId: string) => string,
): BudgetAlert[] {
  if (!settings.budget) return []
  const out: BudgetAlert[] = []
  for (const { categoryId, share } of shares) {
    const level = [...BUDGET_LEVELS].reverse().find((l) => share * 100 >= l)
    if (!level) continue
    const key = `${month}|${categoryId}|${level}`
    if (sent.has(key) || (level === 80 && sent.has(`${month}|${categoryId}|100`))) continue
    const over = level === 100
    out.push({
      key,
      id: keyId(`${month}|${categoryId}`),
      level,
      title: settings.showDetails
        ? over ? `${name(categoryId)}: budget spent` : `${name(categoryId)}: 80% of the budget spent`
        : over ? 'A budget category is fully spent' : 'A budget category is 80% spent',
      body: 'Open Cuneva to see this month’s budget.',
    })
  }
  return out
}

const SENT_KEY = 'cuneva:budget-alerts:v1'

/** The budget alerts already shown this month (other months are forgotten). */
export function budgetAlertsSent(month: string): Set<string> {
  try {
    const list: unknown = JSON.parse(localStorage.getItem(SENT_KEY) ?? '[]')
    return new Set(Array.isArray(list) ? list.filter((k): k is string => typeof k === 'string' && k.startsWith(`${month}|`)) : [])
  } catch {
    return new Set()
  }
}

export function rememberBudgetAlerts(month: string, keys: Iterable<string>): void {
  const all = [...budgetAlertsSent(month), ...keys]
  localStorage.setItem(SENT_KEY, JSON.stringify([...new Set(all)]))
}

/**
 * Show budget alerts at once. Uses the plugin's `notify` command: it is not kept in the
 * plugin's store, so setting the schedule alerts again (`cancelAll`) leaves it alone.
 * Returns how many were shown; 0 without the permission or in a plain browser.
 */
export async function showBudgetAlerts(alerts: BudgetAlert[]): Promise<number> {
  if (!alertsAvailable() || !alerts.length) return 0
  const n = await load()
  if (!(await n.isPermissionGranted())) return 0
  await ensureChannels(n)
  const { invoke } = await import('@tauri-apps/api/core')
  for (const a of alerts) {
    await invoke('plugin:notification|notify', {
      options: { id: a.id, channelId: CHANNEL_BUDGET, title: a.title, body: a.body, autoCancel: true, visibility: n.Visibility.Private },
    })
  }
  return alerts.length
}
