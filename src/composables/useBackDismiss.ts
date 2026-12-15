import { exit, onBackButtonPress, type OnBackButtonPressPayload } from '@tauri-apps/api/app'
import type { PluginListener } from '@tauri-apps/api/core'
import { onBeforeUnmount, onMounted } from 'vue'
import { IS_MOBILE_BUILD, isTauri } from './usePlatform'

/**
 * Open overlays the Android back button should close before navigating:
 * the mobile drawer (sheet), dialogs, alert dialogs, popovers, menus and listboxes
 * rendered by reka-ui all expose `data-state="open"` on their content element.
 */
export const OPEN_OVERLAY_SELECTOR = [
  '[role="dialog"][data-state="open"]',
  '[role="alertdialog"][data-state="open"]',
  '[role="menu"][data-state="open"]',
  '[role="listbox"][data-state="open"]',
].join(', ')

export type BackAction = 'close-overlay' | 'history-back' | 'exit'

/** Pure decision for one back press, in Android's expected order. */
export function decideBackAction(state: { overlayOpen: boolean; canGoBack: boolean }): BackAction {
  if (state.overlayOpen) return 'close-overlay'
  if (state.canGoBack) return 'history-back'
  return 'exit'
}

export function hasOpenOverlay(root: ParentNode = document): boolean {
  return root.querySelector(OPEN_OVERLAY_SELECTOR) !== null
}

/**
 * Closes the topmost overlay the same way the Escape key does: every reka-ui
 * dismissable layer listens for Escape on the document and only the top layer reacts.
 */
export function closeTopOverlay(): void {
  const target = document.activeElement ?? document.body
  target.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true, cancelable: true }))
}

export interface BackHandlerDeps {
  overlayOpen: () => boolean
  closeOverlay: () => void
  historyBack: () => void
  exitApp: () => void
}

/** Runs one back press against the given side effects; returns what it did. */
export function handleBackPress(payload: OnBackButtonPressPayload, deps: BackHandlerDeps): BackAction {
  const action = decideBackAction({ overlayOpen: deps.overlayOpen(), canGoBack: payload.canGoBack })
  if (action === 'close-overlay') deps.closeOverlay()
  else if (action === 'history-back') deps.historyBack()
  else deps.exitApp()
  return action
}

/**
 * Android hardware/gesture back button: close an open overlay first, then go
 * back in the router history, and leave the app at the start of the history.
 * Registers only in an Android/iOS Tauri build; a no-op on desktop and in a browser.
 */
export function useBackDismiss(): void {
  if (!IS_MOBILE_BUILD || !isTauri()) return
  let listener: PluginListener | undefined
  let disposed = false

  onMounted(async () => {
    try {
      const registered = await onBackButtonPress((payload) =>
        handleBackPress(payload, {
          overlayOpen: () => hasOpenOverlay(),
          closeOverlay: closeTopOverlay,
          historyBack: () => window.history.back(),
          exitApp: () => void exit(0),
        }),
      )
      if (disposed) void registered.unregister()
      else listener = registered
    } catch (error) {
      // Without the listener Android keeps its default behaviour (webview history, then close).
      console.warn('Back button handler unavailable', error)
    }
  })

  onBeforeUnmount(() => {
    disposed = true
    void listener?.unregister()
  })
}
