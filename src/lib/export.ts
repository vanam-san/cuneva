import { toast } from 'vue-sonner'
import { isTauri } from '@/composables/usePlatform'
import { isLockedError } from '@/services/access'
import { errorMessage } from '@/services/db'
import { reportError } from '@/services/errors'
import { saveAs } from '@/services/native'

/** Escape one CSV field per RFC 4180 and neutralise spreadsheet formula injection. */
export function csvField(value: unknown): string {
  if (value === null || value === undefined) return ''
  let text = value instanceof Date ? value.toISOString() : String(value)
  if (/^[=+\-@\t\r]/.test(text)) text = `'${text}`
  return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
}

export interface CsvColumn<T> {
  header: string
  value: (row: T) => unknown
}

export function toCsv<T>(rows: readonly T[], columns: readonly CsvColumn<T>[]): string {
  const lines = [columns.map((c) => csvField(c.header)).join(',')]
  for (const row of rows) lines.push(columns.map((c) => csvField(c.value(row))).join(','))
  return lines.join('\r\n')
}

/** Decode a `data:` URL (base64 or percent-encoded) into bytes. */
export function dataUrlToBytes(dataUrl: string): Uint8Array {
  const comma = dataUrl.indexOf(',')
  if (!dataUrl.startsWith('data:') || comma < 0) throw new Error('Not a data URL')
  const meta = dataUrl.slice(5, comma)
  const payload = dataUrl.slice(comma + 1)
  if (/;base64$/i.test(meta)) {
    const bin = atob(payload)
    const out = new Uint8Array(bin.length)
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i)
    return out
  }
  return new TextEncoder().encode(decodeURIComponent(payload))
}

function extensionFilter(filename: string) {
  const ext = /\.([a-z0-9]+)$/i.exec(filename)?.[1]
  return ext ? [{ name: ext.toUpperCase(), extensions: [ext] }] : undefined
}

/**
 * In the Tauri app: show the native save dialog and write the file. Returns
 * the saved path, or null if cancelled. Errors are shown as a toast.
 */
async function saveNative(filename: string, data: Uint8Array | string): Promise<string | null> {
  try {
    const path = await saveAs(filename, data, extensionFilter(filename))
    if (path) toast.success('File saved', { description: path })
    return path
  } catch (e) {
    // The app locked while the dialog was open.
    if (isLockedError(e)) reportError(e, 'Save file')
    else toast.error('Could not save the file', { description: errorMessage(e) })
    return null
  }
}

function clickDownload(href: string, filename: string): void {
  const a = document.createElement('a')
  a.href = href
  a.download = filename
  a.rel = 'noopener'
  document.body.appendChild(a)
  a.click()
  a.remove()
}

/**
 * Save a file: the native save dialog in the Tauri app, a browser download
 * otherwise. Resolves with the saved path (Tauri), the file name (browser), or
 * null if the user cancelled.
 */
export async function downloadBlob(filename: string, blob: Blob): Promise<string | null> {
  if (isTauri()) return saveNative(filename, new Uint8Array(await blob.arrayBuffer()))
  const url = URL.createObjectURL(blob)
  clickDownload(url, filename)
  setTimeout(() => URL.revokeObjectURL(url), 1000)
  return filename
}

export async function downloadText(filename: string, text: string, type = 'text/plain;charset=utf-8'): Promise<string | null> {
  if (isTauri()) return saveNative(filename, text)
  return downloadBlob(filename, new Blob([text], { type }))
}

export async function downloadDataUrl(filename: string, dataUrl: string): Promise<string | null> {
  if (isTauri()) return saveNative(filename, dataUrlToBytes(dataUrl))
  clickDownload(dataUrl, filename)
  return filename
}
