import type { App } from 'vue'
import type { Router } from 'vue-router'
import { toast } from 'vue-sonner'
import { isLockedError } from '@/services/access'
import { errorMessage } from '@/services/db'
import { log } from '@/services/native'

/**
 * App-wide error handling. Every error that is not handled where it happens is
 * written to the log (the native log file in the Tauri app, the console in a
 * browser) and shown as a toast. Nothing is swallowed silently.
 */

const RELOAD_KEY = 'cuneva:chunk-reload'
const TOAST_DEDUPE_MS = 2000

/** True for the errors browsers raise when a lazily loaded chunk cannot be fetched. */
export function isChunkLoadError(e: unknown): boolean {
  if (e instanceof Error && e.name === 'ChunkLoadError') return true
  return /Failed to fetch dynamically imported module|Importing a module script failed|error loading dynamically imported module|Unable to preload CSS/i.test(errorMessage(e))
}

/**
 * Reload once per app version after a chunk failed to load (usually stale files
 * after an update). A second failure for the same version does not reload again,
 * so a missing file can never cause a reload loop. Returns true when it reloaded.
 */
export function reloadOnceForChunkError(
  reload: () => void = () => location.reload(),
  version: string = __APP_VERSION__,
  storage: Pick<Storage, 'getItem' | 'setItem'> = sessionStorage,
): boolean {
  try {
    if (storage.getItem(RELOAD_KEY) === version) return false
    storage.setItem(RELOAD_KEY, version)
  } catch {
    return false
  }
  reload()
  return true
}

/**
 * Whether a Vue error came from setting up or rendering a component (the page
 * cannot be shown) rather than from an event handler or watcher (the page is
 * still usable). `info` is the readable string in development and an
 * error-reference URL ending in the code in production builds.
 */
export function isRenderError(info: string): boolean {
  const code = /#runtime-(\w+)$/.exec(info)?.[1]
  if (code !== undefined) return ['0', '1', '15', 'bc', 'c', 'bm', 'm'].includes(code)
  return ['setup function', 'render function', 'component update', 'beforeCreate hook', 'created hook', 'beforeMount hook', 'mounted hook'].includes(info)
}

let lastToast = { message: '', at: 0 }
let onLockedError: (() => void) | null = null

/**
 * Called instead of a toast when a command is refused because the app is locked (for example
 * after Rust's own idle lock): the app moves to the unlock screen, which is the message.
 */
export function setLockedErrorHandler(handler: (() => void) | null): void {
  onLockedError = handler
}

/** Log an error and show it as a toast (identical toasts within 2 s are merged). */
export function reportError(e: unknown, context: string): void {
  if (onLockedError && isLockedError(e)) {
    void log('info', `${context}: the app is locked`)
    onLockedError()
    return
  }
  const message = errorMessage(e)
  const stack = e instanceof Error && e.stack ? `\n${e.stack}` : ''
  void log('error', `${context}: ${message}${stack}`)
  const now = Date.now()
  if (message === lastToast.message && now - lastToast.at < TOAST_DEDUPE_MS) return
  lastToast = { message, at: now }
  toast.error('Something went wrong', { description: message })
}

/**
 * Install the global handlers. `onStartupError` is called instead of a toast
 * for errors raised before the app has mounted, when there is no UI to show
 * a toast in.
 */
export function installErrorHandlers(
  app: App,
  router: Router,
  options: { target?: Window; isMounted: () => boolean; onStartupError: (e: unknown) => void },
): void {
  const target = options.target ?? window

  app.config.errorHandler = (err, _instance, info) => {
    if (!options.isMounted()) return options.onStartupError(err)
    reportError(err, `Vue error (${info})`)
  }

  router.onError((err, to) => {
    if (isChunkLoadError(err) && reloadOnceForChunkError(() => location.assign(router.resolve(to).href))) return
    reportError(err, `Opening ${to.fullPath} failed`)
  })

  // Vite raises this when a preloaded chunk or stylesheet fails; preventDefault
  // stops it from throwing when we reload instead.
  target.addEventListener('vite:preloadError', (event) => {
    if (reloadOnceForChunkError()) event.preventDefault()
  })

  target.addEventListener('unhandledrejection', (event) => reportError(event.reason, 'Unhandled promise rejection'))

  // Errors without an Error object (for example ResizeObserver loop notices or
  // failed resource loads) are browser noise, not application failures.
  target.addEventListener('error', (event) => {
    if (event.error) reportError(event.error, 'Uncaught error')
  })
}
