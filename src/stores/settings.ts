import { usePreferredReducedMotion, useStorage } from '@vueuse/core'
import { defineStore } from 'pinia'
import { computed, watchEffect } from 'vue'
import { DEFAULT_SETTINGS, SETTINGS_STORAGE_KEY, sanitizeSettings, type AppSettings } from '@/config/settings'
import { appStorage } from '@/services/storage'

/** User preferences (not demo data): survive "Reset demo data". */
export const useSettingsStore = defineStore('settings', () => {
  const settings = useStorage<AppSettings>(SETTINGS_STORAGE_KEY, structuredClone(DEFAULT_SETTINGS), appStorage, {
    serializer: {
      read: (raw) => {
        try {
          return sanitizeSettings(JSON.parse(raw))
        } catch {
          return structuredClone(DEFAULT_SETTINGS)
        }
      },
      write: (value) => JSON.stringify(value),
    },
  })

  const systemMotion = usePreferredReducedMotion()
  const reduceMotion = computed(
    () => settings.value.motion === 'reduce' || (settings.value.motion === 'system' && systemMotion.value === 'reduce'),
  )

  watchEffect(() => {
    if (typeof document === 'undefined') return
    document.documentElement.classList.toggle('reduce-motion', reduceMotion.value)
    document.documentElement.lang = settings.value.locale
  })

  function reset() {
    settings.value = structuredClone(DEFAULT_SETTINGS)
  }

  return {
    settings,
    locale: computed(() => settings.value.locale),
    reduceMotion,
    reset,
  }
})
