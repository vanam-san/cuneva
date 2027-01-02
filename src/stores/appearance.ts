import { usePreferredDark, useStorage } from '@vueuse/core'
import { defineStore } from 'pinia'
import { computed, watch } from 'vue'
import {
  APPEARANCE_STORAGE_KEY,
  DEFAULT_APPEARANCE,
  sanitizeAppearance,
  type AccentId,
  type AppearancePreferences,
  type ThemeMode,
} from '@/config/appearance'
import { syncSystemBars } from '@/services/systemBars'

/** Apply resolved appearance to the document root. Exported for tests. */
export function applyAppearance(root: HTMLElement, prefs: AppearancePreferences, dark: boolean) {
  root.classList.toggle('dark', dark)
  root.dataset.accent = prefs.accent
  root.style.setProperty('--radius', `${prefs.radius}rem`)
  root.style.colorScheme = dark ? 'dark' : 'light'
}

export const useAppearanceStore = defineStore('appearance', () => {
  const prefs = useStorage<AppearancePreferences>(APPEARANCE_STORAGE_KEY, { ...DEFAULT_APPEARANCE }, undefined, {
    serializer: {
      read: (raw) => {
        try {
          return sanitizeAppearance(JSON.parse(raw))
        } catch {
          return { ...DEFAULT_APPEARANCE }
        }
      },
      write: (value) => JSON.stringify(value),
    },
  })

  const systemDark = usePreferredDark()
  const isDark = computed(() => prefs.value.mode === 'dark' || (prefs.value.mode === 'system' && systemDark.value))

  let transitionTimer: ReturnType<typeof setTimeout> | undefined
  watch(
    [prefs, isDark],
    ([value, dark], previous) => {
      if (typeof document === 'undefined') return
      const root = document.documentElement
      // Animate colour changes only for explicit theme switches, not the initial paint.
      if (previous && previous[1] !== dark) {
        root.classList.add('theme-transition')
        clearTimeout(transitionTimer)
        transitionTimer = setTimeout(() => root.classList.remove('theme-transition'), 250)
      }
      applyAppearance(root, value, dark)
      syncSystemBars(dark)
    },
    { immediate: true, deep: true },
  )

  function setMode(mode: ThemeMode) {
    prefs.value.mode = mode
  }
  function setAccent(accent: AccentId) {
    prefs.value.accent = accent
  }
  function setRadius(radius: number) {
    prefs.value.radius = sanitizeAppearance({ ...prefs.value, radius }).radius
  }
  function toggleDark() {
    prefs.value.mode = isDark.value ? 'light' : 'dark'
  }
  function reset() {
    prefs.value = { ...DEFAULT_APPEARANCE }
  }

  return {
    mode: computed(() => prefs.value.mode),
    accent: computed(() => prefs.value.accent),
    radius: computed(() => prefs.value.radius),
    sidebarOpen: computed({
      get: () => prefs.value.sidebarOpen,
      set: (open: boolean) => {
        prefs.value.sidebarOpen = open
      },
    }),
    isDark,
    setMode,
    setAccent,
    setRadius,
    toggleDark,
    reset,
  }
})
