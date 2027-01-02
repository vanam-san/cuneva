import { invoke } from '@tauri-apps/api/core'
import { open, save, type DialogFilter } from '@tauri-apps/plugin-dialog'
import { readFile, readTextFile, stat } from '@tauri-apps/plugin-fs'
import { debug as logDebug, error as logError, info as logInfo, warn as logWarn } from '@tauri-apps/plugin-log'
import { arch, family, locale, platform, type as osType, version as osVersion } from '@tauri-apps/plugin-os'
import { IS_MOBILE_BUILD, isTauri } from '@/composables/usePlatform'

/**
 * Thin, typed wrappers over Tauri plugins. Every function either works in the
 * current environment or throws `UnsupportedError` with a readable reason, so
 * callers can show a message instead of crashing (for example any native call in the browser preview).
 */

export type Support = 'all' | 'desktop'

export class UnsupportedError extends Error {
  constructor(feature: string, reason: string) {
    super(`${feature} ${reason}`)
    this.name = 'UnsupportedError'
  }
}

/** Runtime platform from the OS plugin; `web` outside Tauri. */
export function runtimePlatform(): string {
  if (!isTauri()) return 'web'
  try {
    return platform()
  } catch {
    return IS_MOBILE_BUILD ? 'android' : 'unknown'
  }
}

export function isMobilePlatform(): boolean {
  const p = runtimePlatform()
  return p === 'android' || p === 'ios' || (p !== 'web' && IS_MOBILE_BUILD)
}

/** Whether a feature with the given support level can run here. */
export function isSupported(support: Support): boolean {
  if (!isTauri()) return false
  return support === 'all' || !isMobilePlatform()
}

/** Reason a feature cannot run, or null when it can. */
export function unsupportedReason(support: Support): string | null {
  if (!isTauri()) return 'needs the Tauri app (this is the browser preview)'
  if (support === 'desktop' && isMobilePlatform()) return 'is available on desktop only'
  return null
}

function assertSupported(feature: string, support: Support): void {
  const reason = unsupportedReason(support)
  if (reason) throw new UnsupportedError(feature, reason)
}

// ---------------------------------------------------------------- OS

export interface OsDetails {
  platform: string
  type: string
  version: string
  family: string
  arch: string
  locale: string | null
}

export async function osDetails(): Promise<OsDetails> {
  assertSupported('OS details', 'all')
  return { platform: platform(), type: osType(), version: osVersion(), family: family(), arch: arch(), locale: await locale() }
}

// ---------------------------------------------------------------- dialogs & files

export interface PickedFile {
  path: string
  name: string
}

export function baseName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path
}

// ------------------------------------------------------- system dialogs

let openSystemDialogs = 0

/**
 * True while a system file picker is open. On Android the picker is another activity, so the
 * app goes to the background; the background auto-lock checks this so it does not lock the
 * app halfway through choosing a file.
 */
export function isSystemDialogOpen(): boolean {
  return openSystemDialogs > 0
}

/** Run `show` (a system dialog) with the background lock paused. */
export async function withSystemDialog<T>(show: () => Promise<T>): Promise<T> {
  openSystemDialogs++
  try {
    return await show()
  } finally {
    openSystemDialogs--
  }
}

export async function pickFile(filters?: DialogFilter[]): Promise<PickedFile | null> {
  assertSupported('File dialogs', 'all')
  const path = await withSystemDialog(() => open({ multiple: false, directory: false, filters }))
  return typeof path === 'string' ? { path, name: baseName(path) } : null
}

/**
 * Ask for a file to open and return the location exactly as the system picker gave it (a
 * `content://` URI on Android), for Rust to read. No filters on Android, where unknown file
 * types would be hidden.
 */
export async function pickLocation(filters?: DialogFilter[]): Promise<string | null> {
  assertSupported('File dialogs', 'all')
  const path = await withSystemDialog(() =>
    open({ multiple: false, directory: false, filters: isMobilePlatform() ? undefined : filters }),
  )
  return typeof path === 'string' ? path : null
}

/**
 * Ask where to save a file and return the chosen location (a `content://` URI on Android) without
 * writing anything: Rust writes it. Null when the user cancels.
 */
export async function saveLocation(defaultName: string, filters?: DialogFilter[]): Promise<string | null> {
  assertSupported('Save dialog', 'all')
  const path = await withSystemDialog(() =>
    save({ defaultPath: defaultName, filters: isMobilePlatform() ? undefined : filters }),
  )
  return path ?? null
}

export const MAX_PREVIEW_BYTES = 10 * 1024 * 1024

export async function readBytes(path: string): Promise<Uint8Array> {
  assertSupported('File reading', 'all')
  return readFile(path)
}

export async function fileSize(path: string): Promise<number> {
  assertSupported('File details', 'all')
  return (await stat(path)).size
}

export async function readText(path: string): Promise<string> {
  assertSupported('File reading', 'all')
  return readTextFile(path)
}

/**
 * Ask where to save, then let Rust write the data there, so that a failed save keeps an older file
 * on a computer. Returns the chosen path, or null if the user cancelled.
 */
export async function saveAs(defaultName: string, data: Uint8Array | string, filters?: DialogFilter[]): Promise<string | null> {
  assertSupported('Save dialog', 'all')
  const path = await withSystemDialog(() => save({ defaultPath: defaultName, filters }))
  if (!path) return null
  const bytes = typeof data === 'string' ? new TextEncoder().encode(data) : data
  await invoke('file_save', bytes, { headers: { target: encodeURIComponent(path) } })
  void log('info', `Saved ${baseName(path)}`)
  return path
}

// ---------------------------------------------------------------- logging

export type LogLevel = 'debug' | 'info' | 'warn' | 'error'

/** Write to the native log file (and the console). */
export async function log(level: LogLevel, message: string): Promise<void> {
  const method = level === 'debug' ? 'debug' : level
  console[method](`[app] ${message}`)
  if (!isTauri()) return
  const fn = { debug: logDebug, info: logInfo, warn: logWarn, error: logError }[level]
  try {
    await fn(message)
  } catch {
    // Logging must never break the caller.
  }
}
