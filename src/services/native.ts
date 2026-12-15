import { LogicalPosition, LogicalSize } from '@tauri-apps/api/dpi'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { readText as clipboardRead, writeText as clipboardWrite } from '@tauri-apps/plugin-clipboard-manager'
import { open, save, type DialogFilter } from '@tauri-apps/plugin-dialog'
import { BaseDirectory, readDir, readFile, readTextFile, stat, writeFile, writeTextFile } from '@tauri-apps/plugin-fs'
import { debug as logDebug, error as logError, info as logInfo, warn as logWarn } from '@tauri-apps/plugin-log'
import { isPermissionGranted, requestPermission, sendNotification } from '@tauri-apps/plugin-notification'
import { arch, family, locale, platform, type as osType, version as osVersion } from '@tauri-apps/plugin-os'
import { IS_MOBILE_BUILD, isTauri } from '@/composables/usePlatform'

/**
 * Thin, typed wrappers over Tauri plugins. Every function either works in the
 * current environment or throws `UnsupportedError` with a readable reason, so
 * callers can show a message instead of crashing (for example desktop-only
 * window controls on Android, or any native call in the browser preview).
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

export async function pickFile(filters?: DialogFilter[]): Promise<PickedFile | null> {
  assertSupported('File dialogs', 'all')
  const path = await open({ multiple: false, directory: false, filters })
  return typeof path === 'string' ? { path, name: baseName(path) } : null
}

/** Pick a folder; it and its subfolders become readable (and remembered across restarts). */
export async function pickDirectory(): Promise<string | null> {
  assertSupported('Folder picker', 'all')
  const path = await open({ directory: true, recursive: true, multiple: false })
  return typeof path === 'string' ? path : null
}

export interface DirItem {
  name: string
  path: string
  isDirectory: boolean
  size: number | null
  modified: string | null
}

function join(dir: string, name: string): string {
  const sep = dir.includes('\\') && !dir.includes('/') ? '\\' : '/'
  return dir.endsWith(sep) ? `${dir}${name}` : `${dir}${sep}${name}`
}

export async function listDirectory(dir: string): Promise<DirItem[]> {
  assertSupported('Folder listing', 'all')
  const entries = await readDir(dir)
  return Promise.all(
    entries
      .filter((e) => !e.isSymlink)
      .map(async (e) => {
        const path = join(dir, e.name)
        try {
          const info = await stat(path)
          return { name: e.name, path, isDirectory: e.isDirectory, size: e.isDirectory ? null : info.size, modified: info.mtime ? info.mtime.toISOString() : null }
        } catch {
          return { name: e.name, path, isDirectory: e.isDirectory, size: null, modified: null }
        }
      }),
  )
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
 * Ask where to save, then write the data there. Returns the chosen path, or
 * null if the user cancelled. Falls back to a browser download outside Tauri.
 */
export async function saveAs(defaultName: string, data: Uint8Array | string, filters?: DialogFilter[]): Promise<string | null> {
  assertSupported('Save dialog', 'all')
  const path = await save({ defaultPath: defaultName, filters })
  if (!path) return null
  if (typeof data === 'string') await writeTextFile(path, data)
  else await writeFile(path, data)
  void log('info', `Saved ${baseName(path)}`)
  return path
}

/** Files in the app's private sandbox folder (`$APPDATA/sandbox`), no dialog needed. */
export const sandbox = {
  dir: 'sandbox',
  async write(name: string, text: string): Promise<void> {
    assertSupported('Sandbox files', 'all')
    await writeTextFile(`sandbox/${name}`, text, { baseDir: BaseDirectory.AppData })
  },
  async read(name: string): Promise<string> {
    assertSupported('Sandbox files', 'all')
    return readTextFile(`sandbox/${name}`, { baseDir: BaseDirectory.AppData })
  },
  async list(): Promise<string[]> {
    assertSupported('Sandbox files', 'all')
    return (await readDir('sandbox', { baseDir: BaseDirectory.AppData })).filter((e) => e.isFile).map((e) => e.name)
  },
}

// ---------------------------------------------------------------- clipboard

export async function copyText(text: string): Promise<void> {
  if (isTauri()) return clipboardWrite(text)
  if (!navigator.clipboard) throw new UnsupportedError('Clipboard', 'is not available in this browser')
  return navigator.clipboard.writeText(text)
}

export async function pasteText(): Promise<string> {
  if (isTauri()) return (await clipboardRead()) ?? ''
  if (!navigator.clipboard?.readText) throw new UnsupportedError('Clipboard reading', 'is not available in this browser')
  return navigator.clipboard.readText()
}

// ---------------------------------------------------------------- notifications

export type NotifyResult = 'sent' | 'denied'

export async function notify(title: string, body: string): Promise<NotifyResult> {
  if (!isTauri()) {
    if (typeof Notification === 'undefined') throw new UnsupportedError('Notifications', 'are not available in this browser')
    const perm = Notification.permission === 'default' ? await Notification.requestPermission() : Notification.permission
    if (perm !== 'granted') return 'denied'
    new Notification(title, { body })
    return 'sent'
  }
  let granted = await isPermissionGranted()
  if (!granted) granted = (await requestPermission()) === 'granted'
  if (!granted) return 'denied'
  sendNotification({ title, body })
  return 'sent'
}

// ---------------------------------------------------------------- window (desktop)

export const windowControls = {
  async minimize() {
    assertSupported('Window controls', 'desktop')
    await getCurrentWindow().minimize()
  },
  async toggleMaximize() {
    assertSupported('Window controls', 'desktop')
    await getCurrentWindow().toggleMaximize()
  },
  async close() {
    assertSupported('Window controls', 'desktop')
    await getCurrentWindow().close()
  },
  async setSize(width: number, height: number) {
    assertSupported('Window resizing', 'desktop')
    await getCurrentWindow().setSize(new LogicalSize(width, height))
  },
  async setPosition(x: number, y: number) {
    assertSupported('Window positioning', 'desktop')
    await getCurrentWindow().setPosition(new LogicalPosition(x, y))
  },
  async center() {
    assertSupported('Window positioning', 'desktop')
    await getCurrentWindow().center()
  },
  /** Current logical size and position. */
  async geometry() {
    assertSupported('Window geometry', 'desktop')
    const w = getCurrentWindow()
    const factor = await w.scaleFactor()
    const [size, pos, maximized] = await Promise.all([w.innerSize(), w.outerPosition(), w.isMaximized()])
    return {
      width: Math.round(size.toLogical(factor).width),
      height: Math.round(size.toLogical(factor).height),
      x: Math.round(pos.toLogical(factor).x),
      y: Math.round(pos.toLogical(factor).y),
      maximized,
    }
  },
}

// ---------------------------------------------------------------- global shortcuts (desktop)

export async function registerShortcut(accelerator: string, onPress: () => void): Promise<void> {
  assertSupported('Global shortcuts', 'desktop')
  const gs = await import('@tauri-apps/plugin-global-shortcut')
  if (await gs.isRegistered(accelerator)) await gs.unregister(accelerator)
  await gs.register(accelerator, (event) => {
    if (event.state === 'Pressed') onPress()
  })
}

export async function unregisterShortcut(accelerator: string): Promise<void> {
  if (!isSupported('desktop')) return
  const gs = await import('@tauri-apps/plugin-global-shortcut')
  await gs.unregister(accelerator)
}

export async function focusWindow(): Promise<void> {
  if (!isSupported('desktop')) return
  const w = getCurrentWindow()
  await w.unminimize()
  await w.show()
  await w.setFocus()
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
