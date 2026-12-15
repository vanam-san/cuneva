import { readFileSync } from 'node:fs'
import { fileURLToPath, URL } from 'node:url'
import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

// VERSION is the single source of truth for the application version.
const appVersion = readFileSync(new URL('./VERSION', import.meta.url), 'utf8').trim()

// Set by `tauri android dev` / `tauri ios dev` so physical devices can reach the dev server.
const tauriDevHost = process.env.TAURI_DEV_HOST
// Set inside the Docker toolchain container (see compose.yaml).
const inContainer = Boolean(process.env.VITE_USE_POLLING)

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) },
  },
  define: {
    __APP_VERSION__: JSON.stringify(appVersion),
  },
  clearScreen: false,
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  server: {
    port: 1420,
    strictPort: true,
    host: tauriDevHost || (inContainer ? '0.0.0.0' : false),
    hmr: tauriDevHost ? { protocol: 'ws', host: tauriDevHost, port: 1421 } : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
      usePolling: inContainer,
    },
  },
  build: {
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
  },
})
