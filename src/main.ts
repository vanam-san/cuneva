import { createPinia } from 'pinia'
import { createApp } from 'vue'
import App from './App.vue'
import { renderStartupError } from './lib/startupError'
import { router } from './router'
import { installErrorHandlers } from './services/errors'
import { log } from './services/native'
import { flushStorage, initStorage } from './services/storage'
import './styles/main.css'

const root = document.getElementById('app') as HTMLElement

function startupFailed(e: unknown): void {
  void log('error', `Startup failed: ${e instanceof Error ? (e.stack ?? e.message) : String(e)}`)
  renderStartupError(root, e)
}

async function bootstrap() {
  // Load persisted settings and demo state (SQLite in the Tauri app) before the
  // first render, so pages never flash default data. index.html shows a
  // loading indicator until the app mounts.
  await initStorage()
  window.addEventListener('pagehide', () => void flushStorage())

  let mounted = false
  const app = createApp(App)
  installErrorHandlers(app, router, { isMounted: () => mounted, onStartupError: startupFailed })
  app.use(createPinia())
  app.use(router)
  app.mount(root)
  mounted = true
}

bootstrap().catch(startupFailed)
