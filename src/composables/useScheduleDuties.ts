import { useDebounceFn } from '@vueuse/core'
import { onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { toast } from 'vue-sonner'
import { useConfirm } from '@/composables/useConfirm'
import { isTauri } from '@/composables/usePlatform'
import { todayIso } from '@/lib/register'
import { spentShare } from '@/lib/budget'
import { alertPermissionGranted, alertsAvailable, budgetAlertsSent, HORIZON_DAYS, isBudgetAlertId, planAlerts, planBudgetAlerts, rememberBudgetAlerts, setAlerts, showBudgetAlerts } from '@/services/alerts'
import { reportError } from '@/services/errors'
import { ledgerBackend, type Posted } from '@/services/ledger'
import { log } from '@/services/native'
import { useAccessStore } from '@/stores/access'
import { formatMoney, useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

/** What auto-post posted since the app started, so the Schedules page can offer to undo it. */
export const autoPosted = ref<Posted[]>([])

/**
 * Schedule chores that follow the lock, installed once in App.vue (Phase 6):
 * - after each unlock, post what the auto-post schedules have due (Rust checks the device's
 *   date against the last run: a clock set back posts nothing; after more than 45 days it asks
 *   first);
 * - then, and after every schedule change or alert setting change, set the alerts again;
 * - and show a budget alert for a category that reached 80% or 100% of its money this month.
 * On a computer everything but the alerts runs. In a plain browser (preview data) the same runs
 * once on start, without alerts.
 */
export function useScheduleDuties() {
  const access = useAccessStore()
  const ledger = useLedgerStore()
  const settings = useSettingsStore()
  const confirm = useConfirm()
  const router = useRouter()
  const api = ledgerBackend()
  let active = false

  function describe(o: { amount: number; accountId: string; name: string }) {
    const currency = ledger.accountCurrency(o.accountId)
    return `${o.name} ${formatMoney(Math.abs(o.amount), currency, ledger.decimals(currency))}`
  }

  async function refreshAlerts() {
    if (!active || !alertsAvailable()) return
    try {
      const today = todayIso()
      const prefs = settings.settings.alerts
      const items = await api.scheduleUpcoming(today, HORIZON_DAYS + prefs.billDueDays + 1)
      const count = await setAlerts(planAlerts(items, today, new Date(), prefs, describe))
      void log('info', `${count} schedule alert(s) set`)
    } catch (e) {
      reportError(e, 'Setting the schedule alerts failed')
    }
  }

  /** Budget alerts (Phase 7): a category of this month at 80% or 100%, shown once each. */
  async function checkBudget() {
    if (!active || !alertsAvailable() || !settings.settings.alerts.budget) return
    try {
      const month = todayIso().slice(0, 7)
      const view = await api.budgetView(month)
      const shares = view.lines.flatMap((l) => {
        const share = spentShare(l)
        return share === null ? [] : [{ categoryId: l.categoryId, share }]
      })
      const alerts = planBudgetAlerts(month, shares, budgetAlertsSent(month), settings.settings.alerts, (id) => ledger.categoryById.get(id)?.name ?? 'A category')
      if (await showBudgetAlerts(alerts)) rememberBudgetAlerts(month, alerts.map((a) => a.key))
    } catch (e) {
      reportError(e, 'Checking the budget alerts failed')
    }
  }

  const refreshSoon = useDebounceFn(async () => {
    await refreshAlerts()
    await checkBudget()
  }, 500)

  async function autoPost() {
    const today = todayIso()
    let result = await api.scheduleAutoPost(today)
    if (result.clockBack) {
      toast.warning('Nothing was posted automatically', {
        description: "This device's date is earlier than the last time Cuneva ran. Check the date and time in its settings.",
        duration: 15_000,
      })
      return
    }
    if (result.needsConfirmation) {
      const days = result.daysSinceLastRun ?? 0
      const n = result.needsConfirmation
      const ok = await confirm({
        title: `Post ${n} scheduled transaction${n === 1 ? '' : 's'}?`,
        description: `Cuneva was last opened ${days} days ago. Auto-post schedules have ${n} date${n === 1 ? '' : 's'} due since then; each is posted on its own date. If this device's date looks wrong, choose Not now and check it first.`,
        confirmLabel: 'Post them',
        cancelLabel: 'Not now',
      })
      if (!ok) return
      result = await api.scheduleAutoPost(today, true)
    }
    if (result.posted.length) {
      autoPosted.value = [...autoPosted.value, ...result.posted]
      await ledger.changed()
      toast.success(`${result.posted.length} scheduled transaction${result.posted.length === 1 ? '' : 's'} posted`, {
        description: result.capped ? 'Some schedules had more missed dates; the rest post next time.' : 'They are marked as cleared.',
        action: { label: 'Review', onClick: () => void router.push('/schedules') },
        duration: 10_000,
      })
    }
    for (const f of result.failed) {
      toast.error(`“${f.name}” was not posted`, { description: f.error, action: { label: 'Open', onClick: () => void router.push('/schedules') } })
    }
  }

  async function afterUnlock() {
    active = true
    try {
      await ledger.load()
      await autoPost()
    } catch (e) {
      reportError(e, 'Auto-posting the schedules failed')
    }
    await refreshAlerts()
    await checkBudget()
  }

  onMounted(async () => {
    if (!isTauri()) {
      void afterUnlock()
      return
    }
    if (!alertsAvailable()) return
    try {
      const n = await import('@tauri-apps/plugin-notification')
      // A tap opens the page the alert is about (after the unlock screen).
      await n.onAction((action) => void router.push(isBudgetAlertId(action.notification?.id) ? '/budget' : '/schedules'))
    } catch {
      // No notification plugin: alerts are off, the rest works.
    }
  })

  watch(
    () => access.status,
    (status, was) => {
      if (status === 'unlocked' && was !== 'unlocked') void afterUnlock()
      if (status !== 'unlocked') active = isTauri() ? false : active
    },
    { immediate: true },
  )
  // Schedules change through `ledger.changed()`; alert settings change in Settings.
  watch(() => ledger.revision, () => void refreshSoon())
  watch(() => settings.settings.alerts, () => void refreshSoon(), { deep: true })
  // Allowing notifications sets the alerts straight away.
  watch(alertPermissionGranted, () => void refreshSoon())

  return { refreshAlerts }
}
