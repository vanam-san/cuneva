import { invoke } from '@tauri-apps/api/core'

/** Typed wrappers for the Rust commands in `src-tauri/src/commands`. Tauri only. */

export type Namespace = 'settings' | 'demo'

export interface KvEntry {
  key: string
  value: string
}

export interface Note {
  id: number
  title: string
  body: string
  pinned: boolean
  createdAt: string
  updatedAt: string
}

export interface NoteInput {
  title: string
  body: string
  pinned: boolean
}

export interface Activity {
  id: number
  kind: string
  message: string
  createdAt: string
}

export interface DbInfo {
  path: string
  sizeBytes: number
  schemaVersion: number
  latestVersion: number
  sqliteVersion: string
  journalMode: string
  tables: { name: string; rows: number }[]
}

export interface StorageItem {
  label: string
  path: string
  bytes: number
}

export interface LogTail {
  path: string | null
  lines: string[]
}

export interface Pong {
  echo: string
  receivedAtMs: number
}

export const db = {
  kvLoad: (ns: Namespace) => invoke<KvEntry[]>('kv_load', { ns }),
  kvSet: (ns: Namespace, key: string, value: string) => invoke<void>('kv_set', { ns, key, value }),
  kvRemove: (ns: Namespace, key: string) => invoke<void>('kv_remove', { ns, key }),

  notesList: (query?: string) => invoke<Note[]>('notes_list', { query: query || null }),
  noteCreate: (input: NoteInput) => invoke<Note>('note_create', { input }),
  noteUpdate: (id: number, input: NoteInput) => invoke<Note>('note_update', { id, input }),
  noteDelete: (id: number) => invoke<void>('note_delete', { id }),

  activityList: (limit = 50) => invoke<Activity[]>('activity_list', { limit }),
  activityAdd: (kind: string, message: string) => invoke<Activity>('activity_add', { kind, message }),

  info: () => invoke<DbInfo>('db_info'),
  vacuum: () => invoke<void>('db_vacuum'),
  resetDemo: () => invoke<void>('db_reset_demo'),
}

export const system = {
  storageInfo: () => invoke<StorageItem[]>('storage_info'),
  readRecentLogs: (lines = 200) => invoke<LogTail>('read_recent_logs', { lines }),
  ping: (message: string) => invoke<Pong>('ipc_ping', { message }),
  trayAvailable: () => invoke<boolean>('tray_available'),
  trayMenuAction: (id: 'show' | 'hide' | 'quit') => invoke<void>('tray_menu_action', { id }),
}

/** Normalise an IPC rejection (a string from `AppError`) into a message. */
export function errorMessage(e: unknown): string {
  if (typeof e === 'string') return e
  if (e instanceof Error) return e.message
  return String(e)
}
