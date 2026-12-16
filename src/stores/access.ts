import { defineStore } from 'pinia'
import { ref } from 'vue'

/**
 * State of the admin app lock (PROJECT_SHEET §4, Phase 3).
 *
 * - `needs-setup`: no admin password yet; only the setup wizard is reachable.
 * - `locked`: an admin password exists and the app is locked; only the unlock screen is reachable.
 * - `unlocked`: the app is open; the setup and unlock screens send you to the dashboard.
 * - `inactive`: this build has no access backend yet (Phase 1–2) or runs as a browser
 *   preview; nothing is gated and every screen, including setup and unlock, can be opened.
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
  // The Rust access module (Argon2id verifier, lock state) arrives in Phase 3.
  const status = ref<AccessStatus>('inactive')
  return { status }
})
