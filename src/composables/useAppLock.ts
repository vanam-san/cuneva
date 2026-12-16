import { useEventListener, useIntervalFn } from '@vueuse/core'
import { watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { accessApi, backgroundLockDue, isLockedError } from '@/services/access'
import { reportError } from '@/services/errors'
import { isSystemDialogOpen } from '@/services/native'
import { accessRedirect, useAccessStore } from '@/stores/access'

/** Activity events that count as using the app. */
const ACTIVITY_EVENTS = ['pointerdown', 'keydown', 'wheel', 'touchstart', 'scroll'] as const
/** How often the idle lock is checked. */
export const IDLE_CHECK_MS = 10_000
/** At most one activity report to Rust in this interval. */
export const TOUCH_INTERVAL_MS = 20_000

/**
 * The app lock in the UI, installed once in App.vue:
 * - moves to setup or unlock as soon as the lock state changes;
 * - locks after the idle time set in Settings → Security, and tells Rust about activity so its
 *   own idle lock (which catches a suspended webview) agrees;
 * - locks when the app has been in the background longer than the grace period, except while a
 *   system file picker is open.
 */
export function useAppLock() {
  const access = useAccessStore()
  const router = useRouter()
  const route = useRoute()

  watch(
    () => access.status,
    (status) => {
      const target = accessRedirect(status, route.path)
      if (target && target !== route.path) void router.replace(target)
    },
  )

  function lockNow(reason: string) {
    if (access.status !== 'unlocked') return
    access.lock().catch((e) => reportError(e, `Locking (${reason}) failed`))
  }

  // ---------------------------------------------------------------- idle
  let lastActive = Date.now()
  let lastTouch = Date.now()
  for (const event of ACTIVITY_EVENTS) {
    useEventListener(window, event, () => (lastActive = Date.now()), { passive: true, capture: true })
  }

  function checkIdle(now = Date.now()) {
    if (access.status !== 'unlocked') return
    const idleMs = access.autoLock.idleMinutes * 60_000
    if (idleMs > 0 && now - lastActive >= idleMs) return lockNow('idle')
    if (lastActive > lastTouch && now - lastTouch >= TOUCH_INTERVAL_MS) {
      lastTouch = now
      accessApi.touch().catch((e) => {
        if (isLockedError(e)) access.markLocked()
        else reportError(e, 'Recording activity failed')
      })
    }
  }
  useIntervalFn(() => checkIdle(), IDLE_CHECK_MS)

  // Unlocking counts as activity.
  watch(
    () => access.status,
    (status) => {
      if (status === 'unlocked') lastActive = lastTouch = Date.now()
    },
  )

  // ---------------------------------------------------------- background
  let hiddenAt: number | null = null
  let timer: ReturnType<typeof setTimeout> | undefined

  function lockIfDue() {
    if (backgroundLockDue(hiddenAt, Date.now(), access.autoLock, isSystemDialogOpen())) lockNow('background')
  }

  useEventListener(document, 'visibilitychange', () => {
    clearTimeout(timer)
    if (document.visibilityState === 'hidden') {
      // A system file picker puts the app in the background on purpose: ignore that period.
      hiddenAt = access.status === 'unlocked' && !isSystemDialogOpen() ? Date.now() : null
      if (hiddenAt === null || !access.autoLock.lockOnBackground) return
      const grace = access.autoLock.backgroundGraceSeconds * 1000
      if (grace === 0) lockIfDue()
      else timer = setTimeout(lockIfDue, grace)
    } else {
      // Timers may not run in the background, so check again on return.
      lockIfDue()
      hiddenAt = null
      lastActive = Date.now()
      // Rust may have locked on its own while the app was away.
      access.refresh().catch((e) => reportError(e, 'Reading the lock state failed'))
    }
  })

  return { checkIdle }
}
