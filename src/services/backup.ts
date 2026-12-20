import { invoke } from '@tauri-apps/api/core'
import { normalizePassword, type AccessDetails } from './access'
import { pickLocation, saveLocation } from './native'
import { flushStorage } from './storage'

/**
 * Typed wrappers for the backup commands in `src-tauri/src/commands/backup.rs` (Tauri only),
 * plus the small pure helpers the Backup page and the setup wizard share.
 *
 * Files are chosen with the system picker; the picker's answer (a `content://` URI on Android) is
 * passed to Rust, which reads or writes the file itself. Backup bytes never cross the bridge.
 */

export const BACKUP_EXTENSION = 'cunevabak'

/** What Rust reports about a backup file before a restore, or after an export. */
export interface BackupSummary {
  appVersion: string
  schemaVersion: number
  dbId: string
  createdAt: string
  platform: string
  accounts: number
  transactions: number
  sizeBytes: number
  /** The file is encrypted with a backup password. */
  encrypted: boolean
}

export type LocalBackupKind = 'auto' | 'safety'

/** A backup kept in the app's private storage on this device. */
export interface LocalBackup {
  id: string
  kind: LocalBackupKind
  fileName: string
  createdMs: number
  /** Unknown (null) for an encrypted backup until it is opened. */
  appVersion: string | null
  schemaVersion: number | null
  sizeBytes: number
  encrypted: boolean
}

export interface BackupStatus {
  lastExportMs: number | null
  lastAutoMs: number | null
  /** There is data and no export in the last 30 days. */
  reminderDue: boolean
  /** The user confirmed they understand backups are not encrypted. */
  warningAcknowledged: boolean
  /** New backups are encrypted with the backup password. */
  encrypted: boolean
  /** A backup password is set (kept while encryption is switched off). */
  hasBackupPassword: boolean
  /** Automatic daily backups are on. */
  autoEnabled: boolean
  /** Encrypted or unencrypted has been chosen; exports wait for it. */
  choiceMade: boolean
  autoKeep: number
  safetyKeep: number
}

/** A backup password for the bridge: normalised like the admin password, or null when none. */
function backupPw(password: string | null | undefined): string | null {
  return password ? normalizePassword(password) : null
}

export const backupApi = {
  status: () => invoke<BackupStatus>('backup_status'),
  list: () => invoke<LocalBackup[]>('backup_list'),
  auto: () => invoke<LocalBackup | null>('backup_auto'),
  exportTo: (target: string) => invoke<BackupSummary>('backup_export', { target }),
  exportLocal: (id: string, target: string) => invoke<void>('backup_export_local', { id, target }),
  inspect: (source: string, backupPassword?: string | null) =>
    invoke<BackupSummary>('backup_inspect', { source, backupPassword: backupPw(backupPassword) }),
  restore: (source: string, password: string, backupPassword?: string | null) =>
    invoke<BackupSummary>('backup_restore', {
      source,
      password: normalizePassword(password),
      backupPassword: backupPw(backupPassword),
    }),
  restoreLocal: (id: string, password: string, backupPassword?: string | null) =>
    invoke<BackupSummary>('backup_restore_local', {
      id,
      password: normalizePassword(password),
      backupPassword: backupPw(backupPassword),
    }),
  /** On with a new password, on again with the saved one (no password), or off. */
  setEncryption: (enabled: boolean, password?: string | null) =>
    invoke<BackupStatus>('backup_set_encryption', { enabled, password: backupPw(password) }),
  setAuto: (enabled: boolean) => invoke<BackupStatus>('backup_set_auto', { enabled }),
  /** `password` null: open the restored data without an admin password (D26). */
  setupRestore: (source: string, password: string | null, backupPassword?: string | null) =>
    invoke<AccessDetails>('access_setup_restore', {
      source,
      password: password === null ? null : normalizePassword(password),
      backupPassword: backupPw(backupPassword),
    }),
}

/** `Cuneva_backup_2026-12-16_1530.cunevabak`, in local time. */
export function backupFileName(date: Date = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0')
  const day = `${date.getFullYear()}-${p(date.getMonth() + 1)}-${p(date.getDate())}`
  return `Cuneva_backup_${day}_${p(date.getHours())}${p(date.getMinutes())}.${BACKUP_EXTENSION}`
}

/** `12.3 KB`, `4.5 MB`. */
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  const units = ['KB', 'MB', 'GB']
  let value = bytes / 1024
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit++
  }
  return `${value.toFixed(value < 10 ? 1 : 0)} ${units[unit]}`
}

/** A date and time for people, in the device's locale. */
export function formatWhen(value: number | string): string {
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return String(value)
  return date.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
}

/** `3 accounts, 1 transaction`. */
export function describeContents(summary: Pick<BackupSummary, 'accounts' | 'transactions'>): string {
  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`
  return `${plural(summary.accounts, 'account')}, ${plural(summary.transactions, 'transaction')}`
}

export const KIND_LABEL: Record<LocalBackupKind, string> = {
  auto: 'Automatic',
  safety: 'Before a restore',
}

/**
 * Ask where to save a new backup. The extension filter is not used on Android: the system
 * picker does not know `.cunevabak` and would offer no matching location.
 */
export function chooseBackupTarget(name = backupFileName()): Promise<string | null> {
  return saveLocation(name, [{ name: 'Cuneva backup', extensions: [BACKUP_EXTENSION] }])
}

/**
 * Ask for a backup file to restore. No filter is used: Android does not recognise the
 * extension and would hide the file. Rust checks whatever is picked.
 */
export function chooseBackupSource(): Promise<string | null> {
  return pickLocation()
}

/**
 * Write pending settings to the current data file first, so nothing queued is written into the
 * restored file afterwards; then run the restore.
 */
export async function runRestore<T>(restore: () => Promise<T>): Promise<T> {
  await flushStorage()
  return restore()
}

const RESTORED_KEY = 'cuneva:restored'

/** How the app reloads; replaceable in tests. */
export const pageReload = { reload: () => window.location.reload() }

/** Reload the app so every store reads the restored data, and say so once it has loaded. */
export function reloadAfterRestore(message: string): void {
  try {
    sessionStorage.setItem(RESTORED_KEY, message)
  } catch {
    // The message is a courtesy; the reload matters.
  }
  pageReload.reload()
}

/** The message left by `reloadAfterRestore`, read once. */
/** The id of the export-reminder toast, so the Backup page can close it. */
export const BACKUP_REMINDER_TOAST = 'backup-reminder'

export function takeRestoredMessage(): string | null {
  try {
    const message = sessionStorage.getItem(RESTORED_KEY)
    sessionStorage.removeItem(RESTORED_KEY)
    return message
  } catch {
    return null
  }
}
