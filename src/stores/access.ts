import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { isTauri } from '@/composables/usePlatform'
import { accessApi, DEFAULT_AUTO_LOCK, type AccessDetails, type AutoLock } from '@/services/access'
import { backupApi } from '@/services/backup'

/**
 * State of the admin app lock (PROJECT_SHEET §4, Phase 3). Rust holds the real lock; this store
 * mirrors it for routing and the lock screens.
 *
 * - `needs-setup`: not set up yet; only the setup wizard is reachable.
 * - `locked`: an admin password exists and the app is locked; only the unlock screen is reachable.
 * - `unlocked`: the app is open; the setup and unlock screens send you to the dashboard. Without an
 *   admin password (`hasPassword` false, D26) it stays here and never locks.
 * - `inactive`: a plain browser preview, which has no lock; nothing is gated and every screen,
 *   including setup and unlock, can be opened (with a notice).
 */
export type AccessStatus = 'needs-setup' | 'locked' | 'unlocked' | 'inactive'

export const SETUP_PATH = '/setup'
export const UNLOCK_PATH = '/unlock'

/**
 * Where the router must send a navigation to `path`, or `null` to let it through.
 * Pure so every state can be unit-tested.
 */
export function accessRedirect(status: AccessStatus, path: string): string | null {
  switch (status) {
    case 'needs-setup':
      return path === SETUP_PATH ? null : SETUP_PATH
    case 'locked':
      return path === UNLOCK_PATH ? null : UNLOCK_PATH
    case 'unlocked':
      return path === SETUP_PATH || path === UNLOCK_PATH ? '/' : null
    case 'inactive':
      return null
  }
}

export const useAccessStore = defineStore('access', () => {
  const status = ref<AccessStatus>('inactive')
  const details = ref<AccessDetails | null>(null)
  const lockListeners = new Set<() => void>()

  const autoLock = computed<AutoLock>(() => details.value?.autoLock ?? DEFAULT_AUTO_LOCK)
  const retryAfterSeconds = computed(() => details.value?.retryAfterSeconds ?? 0)
  /** An admin password is set. The browser preview shows the screens as if one were. */
  const hasPassword = computed(() => details.value?.hasPassword ?? true)

  function apply(next: AccessDetails) {
    const was = status.value
    details.value = next
    status.value = next.state
    // Data held in the UI must not outlive the lock (PROJECT_SHEET §6).
    if (was === 'unlocked' && next.state !== 'unlocked') {
      for (const listener of lockListeners) listener()
    }
  }

  /** Read the lock state from Rust before the first navigation. Fails closed: an error stops startup. */
  async function init() {
    if (!isTauri()) {
      status.value = 'inactive'
      return
    }
    apply(await accessApi.status())
  }

  async function refresh() {
    if (status.value === 'inactive') return
    apply(await accessApi.status())
  }

  /** Run an access call, then re-read the status if it failed (failed tries, retry wait). */
  async function call(run: () => Promise<AccessDetails>) {
    try {
      apply(await run())
    } catch (e) {
      await refresh().catch(() => undefined)
      throw e
    }
  }

  const setup = (password: string | null, baseCurrency: string) => call(() => accessApi.setup(password, baseCurrency))
  const unlock = (password: string) => call(() => accessApi.unlock(password))
  const changePassword = (current: string, next: string) => call(() => accessApi.changePassword(current, next))
  const removePassword = (current: string) => call(() => accessApi.removePassword(current))
  const setAutoLock = (value: AutoLock) => call(() => accessApi.setAutoLock(value))
  /**
   * First run: restore a backup (a location from the file picker) and set a new admin password, or
   * none (`null`).
   * The page reloads right after, so the new "unlocked" state is not applied here: it would start
   * the unlock work (redirect, schedule chores, ledger load), whose replies would then arrive in
   * the reloading page as errors. The reloaded page reads the state from Rust.
   */
  async function setupRestore(source: string, password: string | null, backupPassword?: string | null): Promise<void> {
    try {
      await backupApi.setupRestore(source, password, backupPassword)
    } catch (e) {
      await refresh().catch(() => undefined)
      throw e
    }
  }

  async function lock() {
    if (status.value !== 'unlocked' || !hasPassword.value) return
    await call(() => accessApi.lock())
  }

  /** A command was refused with `Locked` (for example after Rust's own idle lock). */
  function markLocked() {
    if (status.value !== 'unlocked' || !details.value) return
    apply({ ...details.value, state: 'locked' })
    void refresh().catch(() => undefined)
  }

  /** Run `listener` whenever the app locks; returns a function that removes it. */
  function onLock(listener: () => void): () => void {
    lockListeners.add(listener)
    return () => lockListeners.delete(listener)
  }

  return {
    status,
    details,
    autoLock,
    retryAfterSeconds,
    hasPassword,
    init,
    refresh,
    setup,
    setupRestore,
    unlock,
    lock,
    changePassword,
    removePassword,
    setAutoLock,
    markLocked,
    onLock,
  }
})
