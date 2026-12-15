import { useStorage } from '@vueuse/core'
import type { Ref } from 'vue'
import { demoStorageKey, registerDemoReset } from '@/lib/demoData'
import { appStorage } from '@/services/storage'

interface Envelope<T> {
  v: number
  data: T
}

export interface PersistentStateOptions<T> {
  /** Bump when the stored shape changes; older data is discarded instead of crashing. */
  version: number
  defaults: () => T
  /** Return the value if valid, otherwise null to fall back to defaults. */
  validate?: (raw: unknown) => T | null
}

/**
 * Versioned, validated demo state, persisted to SQLite in the Tauri app and to
 * localStorage in a browser (see `services/storage`). Callers only depend on
 * the returned ref and `reset`.
 */
export function usePersistentState<T>(name: string, options: PersistentStateOptions<T>): { state: Ref<T>; reset: () => void } {
  const key = demoStorageKey(name)
  const state = useStorage<T>(key, options.defaults(), appStorage, {
    serializer: {
      read: (raw) => {
        try {
          const parsed = JSON.parse(raw) as Envelope<unknown>
          if (!parsed || parsed.v !== options.version) return options.defaults()
          const value = options.validate ? options.validate(parsed.data) : (parsed.data as T)
          return value ?? options.defaults()
        } catch {
          return options.defaults()
        }
      },
      write: (value) => JSON.stringify({ v: options.version, data: value } satisfies Envelope<T>),
    },
  })
  const reset = () => {
    state.value = options.defaults()
  }
  registerDemoReset(name, reset)
  return { state, reset }
}
