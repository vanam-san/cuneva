import { invoke } from '@tauri-apps/api/core'

/** Typed wrappers for the Rust commands in `src-tauri/src/commands`. Tauri only. */

export type Namespace = 'settings'

export interface KvEntry {
  key: string
  value: string
}

export const db = {
  kvLoad: (ns: Namespace) => invoke<KvEntry[]>('kv_load', { ns }),
  kvSet: (ns: Namespace, key: string, value: string) => invoke<void>('kv_set', { ns, key, value }),
  kvRemove: (ns: Namespace, key: string) => invoke<void>('kv_remove', { ns, key }),
}

export const system = {
  trayAvailable: () => invoke<boolean>('tray_available'),
  trayMenuAction: (id: 'show' | 'hide' | 'quit') => invoke<void>('tray_menu_action', { id }),
}

/** Normalise an IPC rejection (a string from `AppError`) into a message. */
export function errorMessage(e: unknown): string {
  if (typeof e === 'string') return e
  if (e instanceof Error) return e.message
  return String(e)
}
