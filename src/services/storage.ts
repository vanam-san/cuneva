import { ref } from 'vue'
import { isTauri } from '@/composables/usePlatform'
import { SETTINGS_STORAGE_KEY } from '@/config/settings'
import { db, errorMessage, type Namespace } from './db'

/**
 * App storage for settings.
 *
 * In the Tauri app the values live in SQLite (the `settings` table).
 * `initStorage()` loads them into memory before the app mounts, so
 * reads stay synchronous; writes go to SQLite in order, coalesced per key.
 * In a plain browser (Vite dev server, tests) the same keys use localStorage.
 *
 * Appearance is deliberately not stored here: index.html reads it from
 * localStorage before first paint.
 */

export type StorageBackend = 'sqlite' | 'localStorage'

const IMPORT_MARKER = 'cuneva:meta:sqlite-import-v1'
const WRITE_DELAY_MS = 120

const cache = new Map<string, string>()
const pending = new Map<string, string | null>()
let backend: StorageBackend = 'localStorage'
let timer: ReturnType<typeof setTimeout> | undefined
let flushing: Promise<void> | null = null

/** Reactive storage status (backend, last error, items imported). */
export const storageStatus = ref<{ backend: StorageBackend; error: string | null; imported: number }>({
  backend: 'localStorage',
  error: null,
  imported: 0,
})

const NAMESPACE: Namespace = 'settings'

function schedule() {
  clearTimeout(timer)
  timer = setTimeout(() => void flushStorage(), WRITE_DELAY_MS)
}

/** Write all queued changes to SQLite. Resolves once they are stored. */
export async function flushStorage(): Promise<void> {
  clearTimeout(timer)
  // Writes run one batch at a time so a newer value can never be overtaken.
  while (flushing) await flushing
  if (!pending.size) return
  const batch = [...pending]
  pending.clear()
  flushing = (async () => {
    for (const [key, value] of batch) {
      try {
        if (value === null) await db.kvRemove(NAMESPACE, key)
        else await db.kvSet(NAMESPACE, key, value)
      } catch (e) {
        storageStatus.value.error = `Could not save “${key}”: ${errorMessage(e)}`
        console.error(storageStatus.value.error)
      }
    }
  })()
  try {
    await flushing
  } finally {
    flushing = null
  }
  if (pending.size) await flushStorage()
}

/** Storage-like object accepted by VueUse `useStorage`. */
export const appStorage = {
  getItem(key: string): string | null {
    return backend === 'sqlite' ? (cache.get(key) ?? null) : localStorage.getItem(key)
  },
  setItem(key: string, value: string): void {
    if (backend !== 'sqlite') return localStorage.setItem(key, value)
    if (cache.get(key) === value) return
    cache.set(key, value)
    pending.set(key, value)
    schedule()
  },
  removeItem(key: string): void {
    if (backend !== 'sqlite') return localStorage.removeItem(key)
    if (!cache.has(key)) return
    cache.delete(key)
    pending.set(key, null)
    schedule()
  },
  get length(): number {
    return backend === 'sqlite' ? cache.size : localStorage.length
  },
  key(index: number): string | null {
    return backend === 'sqlite' ? ([...cache.keys()][index] ?? null) : localStorage.key(index)
  },
}

function isMigratableKey(key: string): boolean {
  return key === SETTINGS_STORAGE_KEY
}

/**
 * Copy settings saved by earlier, localStorage-only versions
 * into SQLite once. Values already in SQLite win. The localStorage copies are
 * left in place (read-only from then on), so nothing is lost if the import fails.
 */
async function importLocalStorageOnce(): Promise<number> {
  if (cache.has(IMPORT_MARKER)) return 0
  let imported = 0
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i)
    if (!key || !isMigratableKey(key) || cache.has(key)) continue
    const value = localStorage.getItem(key)
    if (value === null) continue
    appStorage.setItem(key, value)
    imported++
  }
  appStorage.setItem(IMPORT_MARKER, new Date().toISOString())
  await flushStorage()
  return imported
}

/**
 * Load persisted state before the app mounts. Inside Tauri this switches to
 * SQLite; if the database cannot be read the app keeps working on localStorage
 * and logs the error.
 */
export async function initStorage(): Promise<StorageBackend> {
  if (!isTauri()) return backend
  try {
    const settings = await db.kvLoad('settings')
    cache.clear()
    for (const { key, value } of settings) cache.set(key, value)
    backend = 'sqlite'
    storageStatus.value.backend = 'sqlite'
    storageStatus.value.imported = await importLocalStorageOnce()
  } catch (e) {
    backend = 'localStorage'
    storageStatus.value = { backend, error: `SQLite unavailable, using browser storage: ${errorMessage(e)}`, imported: 0 }
    console.error(storageStatus.value.error)
  }
  return backend
}

export function storageBackend(): StorageBackend {
  return backend
}

/** Test hook: return to a clean, localStorage-backed state. */
export function __resetStorageForTests(next: StorageBackend = 'localStorage', seed: Record<string, string> = {}): void {
  clearTimeout(timer)
  pending.clear()
  cache.clear()
  for (const [k, v] of Object.entries(seed)) cache.set(k, v)
  backend = next
  storageStatus.value = { backend: next, error: null, imported: 0 }
}
