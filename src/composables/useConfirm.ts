import { reactive } from 'vue'
import { useSettingsStore } from '@/stores/settings'

export interface ConfirmOptions {
  title: string
  description?: string
  confirmLabel?: string
  cancelLabel?: string
  destructive?: boolean
  /** Skip the dialog when the user disabled delete confirmations in Settings → General. */
  respectSkipSetting?: boolean
}

interface ConfirmState extends ConfirmOptions {
  open: boolean
  resolve?: (ok: boolean) => void
}

/** Shared state rendered by the single <ConfirmDialog> mounted in App.vue. */
export const confirmState = reactive<ConfirmState>({ open: false, title: '' })

/** Promise-based confirmation dialog: `if (await confirm({...})) doIt()`. */
export function useConfirm() {
  const settings = useSettingsStore()
  return (options: ConfirmOptions): Promise<boolean> => {
    if (options.respectSkipSetting && !settings.settings.confirmDeletes) return Promise.resolve(true)
    confirmState.resolve?.(false)
    return new Promise((resolve) => {
      Object.assign(confirmState, { confirmLabel: 'Confirm', cancelLabel: 'Cancel', destructive: false, description: undefined, ...options, open: true, resolve })
    })
  }
}

export function settleConfirm(ok: boolean) {
  confirmState.resolve?.(ok)
  confirmState.resolve = undefined
  confirmState.open = false
}
