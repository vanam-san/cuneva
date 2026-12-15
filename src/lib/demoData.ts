/**
 * Central registry for demo data so "Reset demo data" can restore every
 * feature, including ones whose stores have not been loaded yet.
 *
 * All persisted demo state lives under the `uitemplate:demo:` key prefix: in
 * SQLite inside the Tauri app, in localStorage in a browser (services/storage).
 * Live stores additionally register a reset callback so open pages update
 * immediately.
 */
export const DEMO_STORAGE_PREFIX = 'uitemplate:demo:'

const resetters = new Map<string, () => void>()

export function demoStorageKey(name: string): string {
  return `${DEMO_STORAGE_PREFIX}${name}`
}

export function registerDemoReset(name: string, reset: () => void): void {
  resetters.set(name, reset)
}

/** Remove all persisted demo state and reset every live store. Returns the number of keys cleared. */
export function resetAllDemoData(storage: Pick<Storage, 'length' | 'key' | 'removeItem'> = localStorage): number {
  const keys: string[] = []
  for (let i = 0; i < storage.length; i++) {
    const key = storage.key(i)
    if (key?.startsWith(DEMO_STORAGE_PREFIX)) keys.push(key)
  }
  keys.forEach((k) => storage.removeItem(k))
  resetters.forEach((reset) => reset())
  return keys.length
}
