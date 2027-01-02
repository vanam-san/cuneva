import { invoke } from '@tauri-apps/api/core'
import { errorMessage } from './db'
import type { Currency } from './ledger/types'

/** Typed wrappers for the app-lock commands in `src-tauri/src/commands/access.rs` (Tauri only). */

export type LockState = 'needs-setup' | 'locked' | 'unlocked'

export interface AutoLock {
  /** Lock after this many idle minutes; 0 = off. */
  idleMinutes: number
  /** Lock when the app goes to the background. */
  lockOnBackground: boolean
  /** Seconds the app may stay in the background before it locks. */
  backgroundGraceSeconds: number
}

export interface AccessDetails {
  state: LockState
  /** Seconds before the next password is checked (0 = now). */
  retryAfterSeconds: number
  failedAttempts: number
  autoLock: AutoLock
  /** An unreadable access file was moved aside, so setup runs again. */
  damagedFileMoved: boolean
  /** An admin password is set. Without one the app never locks (PROJECT_SHEET D26). */
  hasPassword: boolean
}

export interface SetupOptions {
  currencies: Currency[]
  /** The data file already has accounts or transactions; setup keeps them. */
  existingData: boolean
}

export const DEFAULT_AUTO_LOCK: AutoLock = { idleMinutes: 5, lockOnBackground: true, backgroundGraceSeconds: 30 }

/** Same rules as `src-tauri/src/access/verifier.rs`. */
export const MIN_PASSWORD_CHARS = 8
export const MAX_PASSWORD_BYTES = 1024

/**
 * Passwords are compared as bytes, so the same text typed on two keyboards must give the same
 * bytes: normalise to Unicode NFC before it leaves the UI.
 */
export function normalizePassword(password: string): string {
  return password.normalize('NFC')
}

/** Shown before setup is finished, or the password removed, without an admin password (D26). */
export const NO_PASSWORD_WARNING =
  'Without a password, anyone who can use this device can open Cuneva and see your money. You can set a password at any time in Settings → Security.'

/** A message for a new password that Rust would refuse, or null when it is acceptable. */
export function newPasswordProblem(password: string): string | null {
  const p = normalizePassword(password)
  if ([...p].length < MIN_PASSWORD_CHARS) return `Use at least ${MIN_PASSWORD_CHARS} characters.`
  if (new TextEncoder().encode(p).length > MAX_PASSWORD_BYTES) return 'This password is too long.'
  return null
}

export const accessApi = {
  status: () => invoke<AccessDetails>('access_status'),
  setupOptions: () => invoke<SetupOptions>('access_setup_options'),
  /** `password` null: set up without an admin password (D26). */
  setup: (password: string | null, baseCurrency: string) =>
    invoke<AccessDetails>('access_setup', { password: password === null ? null : normalizePassword(password), baseCurrency }),
  unlock: (password: string) => invoke<AccessDetails>('access_unlock', { password: normalizePassword(password) }),
  lock: () => invoke<AccessDetails>('access_lock'),
  touch: () => invoke<AccessDetails>('access_touch'),
  changePassword: (current: string, newPassword: string) =>
    invoke<AccessDetails>('access_change_password', {
      current: normalizePassword(current),
      newPassword: normalizePassword(newPassword),
    }),
  removePassword: (current: string) => invoke<AccessDetails>('access_remove_password', { current: normalizePassword(current) }),
  setAutoLock: (autoLock: AutoLock) => invoke<AccessDetails>('access_set_auto_lock', { autoLock }),
}

/** Prefixes of the `AppError` messages in `src-tauri/src/error.rs`. */
const PREFIXES = {
  locked: 'locked:',
  'wrong-password': 'wrong password:',
  'retry-later': 'retry later:',
  'backup-password-needed': 'backup password needed:',
  'wrong-backup-password': 'wrong backup password:',
} as const

export type AccessErrorKind = keyof typeof PREFIXES

export function accessErrorKind(e: unknown): AccessErrorKind | null {
  const message = errorMessage(e)
  for (const [kind, prefix] of Object.entries(PREFIXES) as [AccessErrorKind, string][]) {
    if (message.startsWith(prefix)) return kind
  }
  return null
}

export function isLockedError(e: unknown): boolean {
  return accessErrorKind(e) === 'locked'
}

/** The message after the prefix, for showing to the user. */
export function accessErrorText(e: unknown): string {
  const message = errorMessage(e)
  const kind = accessErrorKind(e)
  const text = kind ? message.slice(PREFIXES[kind].length).trim() : message.replace(/^invalid input:\s*/, '')
  return text.charAt(0).toUpperCase() + text.slice(1) + (/[.!?]$/.test(text) ? '' : '.')
}

/**
 * Should the app lock now, after being in the background since `hiddenAt`?
 * The webview may pause timers in the background, so this is checked again on return.
 */
export function backgroundLockDue(hiddenAt: number | null, now: number, autoLock: AutoLock, systemDialogOpen: boolean): boolean {
  if (hiddenAt === null || !autoLock.lockOnBackground || systemDialogOpen) return false
  return now - hiddenAt >= autoLock.backgroundGraceSeconds * 1000
}
