/// <reference types="vite/client" />

/** Application version injected from the root VERSION file at build time. */
declare const __APP_VERSION__: string

interface ImportMetaEnv {
  /** Set by the Tauri CLI during `tauri dev/build`: windows, macos, linux, android, ios. */
  readonly TAURI_ENV_PLATFORM?: string
  readonly TAURI_ENV_DEBUG?: string
}
