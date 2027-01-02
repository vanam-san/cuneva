/** Added to the page by MainActivity.kt; absent on desktop and in a browser. */
interface SystemBarsBridge {
  setDark(dark: boolean): void
}

declare global {
  interface Window {
    CunevaSystemBars?: SystemBarsBridge
  }
}

/**
 * Tell Android which theme the app shows, so the clock, notification and battery icons in the
 * status bar stay readable when it differs from the phone's theme.
 */
export function syncSystemBars(dark: boolean): void {
  window.CunevaSystemBars?.setDark(dark)
}
