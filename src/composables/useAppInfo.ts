import { invoke } from '@tauri-apps/api/core'
import { onMounted, ref } from 'vue'
import { isTauri } from './usePlatform'

export interface AppInfo {
  name: string
  version: string
  identifier: string
  os: string
  family: string
  arch: string
  debug: boolean
  /** `native` when reported by the Rust backend, `browser` for the web preview. */
  source: 'native' | 'browser'
}

function browserInfo(): AppInfo {
  return {
    name: 'Tauri Vue UI Template',
    version: __APP_VERSION__,
    identifier: 'dev.uitemplate.tauri',
    os: 'browser',
    family: 'web',
    arch: 'unknown',
    debug: import.meta.env.DEV,
    source: 'browser',
  }
}

/** Application/platform info from the Rust `app_info` command, with a browser fallback. */
export function useAppInfo() {
  const info = ref<AppInfo>(browserInfo())
  const error = ref<string | null>(null)
  const loading = ref(isTauri())

  onMounted(async () => {
    if (!isTauri()) return
    try {
      const native = await invoke<Omit<AppInfo, 'source'>>('app_info')
      info.value = { ...native, source: 'native' }
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
    } finally {
      loading.value = false
    }
  })

  return { info, error, loading }
}
