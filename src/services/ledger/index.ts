import { isTauri } from '@/composables/usePlatform'
import { previewLedger } from './preview'
import { tauriLedger } from './tauri'
import type { LedgerBackend } from './types'

export * from './types'
export { PREVIEW_STORAGE_KEY } from './preview'

/**
 * The ledger for this environment: SQLite over IPC inside the Tauri app, or clearly labelled
 * preview data in localStorage in a plain browser (Vite dev server, tests).
 */
export function ledgerBackend(): LedgerBackend {
  return isTauri() ? tauriLedger : previewLedger
}

/** Shown wherever preview data could be mistaken for real data. */
export const PREVIEW_NOTICE = 'Preview data: stored in this browser only, not in the Cuneva app.'
