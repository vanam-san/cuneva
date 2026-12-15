import { ref } from 'vue'
import { toast } from 'vue-sonner'
import { errorMessage } from '@/services/db'
import { log } from '@/services/native'

/**
 * Run a native call with a busy flag and a toast on failure, so permission
 * denials and platform errors show a message instead of an unhandled rejection.
 */
export function useNativeAction() {
  const busy = ref(false)
  const lastError = ref<string | null>(null)

  async function run<T>(label: string, action: () => Promise<T>): Promise<T | undefined> {
    busy.value = true
    lastError.value = null
    try {
      return await action()
    } catch (e) {
      const message = errorMessage(e)
      lastError.value = message
      toast.error(`${label} failed`, { description: message })
      void log('warn', `${label} failed: ${message}`)
      return undefined
    } finally {
      busy.value = false
    }
  }

  return { busy, lastError, run }
}
