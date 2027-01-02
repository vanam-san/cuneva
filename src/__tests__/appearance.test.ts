import { readFileSync } from 'node:fs'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { APPEARANCE_STORAGE_KEY, DEFAULT_APPEARANCE, sanitizeAppearance } from '@/config/appearance'
import { useAppearanceStore } from '@/stores/appearance'

describe('sanitizeAppearance', () => {
  it('returns defaults for garbage input', () => {
    expect(sanitizeAppearance(null)).toEqual(DEFAULT_APPEARANCE)
    expect(sanitizeAppearance('x')).toEqual(DEFAULT_APPEARANCE)
  })

  it('keeps valid fields and replaces invalid ones individually', () => {
    expect(sanitizeAppearance({ mode: 'dark', accent: 'neon', radius: 9, sidebarOpen: false })).toEqual({
      mode: 'dark',
      accent: DEFAULT_APPEARANCE.accent,
      radius: DEFAULT_APPEARANCE.radius,
      sidebarOpen: false,
    })
  })
})

describe('appearance store', () => {
  beforeEach(() => {
    localStorage.clear()
    document.documentElement.className = ''
    setActivePinia(createPinia())
  })

  it('applies dark mode, accent and radius to <html>', async () => {
    const store = useAppearanceStore()
    store.setMode('dark')
    store.setAccent('rose')
    store.setRadius(0.3)
    await nextTick()
    const root = document.documentElement
    expect(root.classList.contains('dark')).toBe(true)
    expect(root.dataset.accent).toBe('rose')
    expect(root.style.getPropertyValue('--radius')).toBe('0.3rem')
  })

  it('persists preferences to localStorage', async () => {
    const store = useAppearanceStore()
    store.setMode('light')
    store.setAccent('teal')
    await nextTick()
    const saved = JSON.parse(localStorage.getItem(APPEARANCE_STORAGE_KEY) ?? '{}')
    expect(saved).toMatchObject({ mode: 'light', accent: 'teal' })
  })

  it('restores sanitized preferences on startup', () => {
    localStorage.setItem(APPEARANCE_STORAGE_KEY, JSON.stringify({ mode: 'dark', accent: 'green', radius: 1 }))
    const store = useAppearanceStore()
    expect(store.mode).toBe('dark')
    expect(store.accent).toBe('green')
    expect(store.radius).toBe(1)
    expect(store.isDark).toBe(true)
  })

  it('toggleDark flips between explicit light and dark', () => {
    const store = useAppearanceStore()
    store.setMode('light')
    store.toggleDark()
    expect(store.mode).toBe('dark')
    store.toggleDark()
    expect(store.mode).toBe('light')
  })

  it('clamps out-of-range radius values', () => {
    const store = useAppearanceStore()
    store.setRadius(-2)
    expect(store.radius).toBe(DEFAULT_APPEARANCE.radius)
  })
})

describe('Android status bar icons', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })
  afterEach(() => {
    delete window.CunevaSystemBars
  })

  it('follow the app theme from the start and on every change', async () => {
    const setDark = vi.fn()
    window.CunevaSystemBars = { setDark }
    localStorage.setItem(APPEARANCE_STORAGE_KEY, JSON.stringify({ mode: 'light' }))
    const store = useAppearanceStore()
    expect(setDark).toHaveBeenLastCalledWith(false)
    store.setMode('dark')
    await nextTick()
    expect(setDark).toHaveBeenLastCalledWith(true)
  })

  it('are left alone where there is no Android bridge', () => {
    expect(() => useAppearanceStore().setMode('dark')).not.toThrow()
  })

  it('use a bridge that the release build keeps', () => {
    const android = 'src-tauri/gen/android/app'
    const activity = readFileSync(`${android}/src/main/java/dev/vanam/cuneva/MainActivity.kt`, 'utf8')
    expect(activity).toContain('addJavascriptInterface(SystemBars(), "CunevaSystemBars")')
    expect(activity).toContain('isAppearanceLightStatusBars = !dark')
    expect(readFileSync(`${android}/proguard-rules.pro`, 'utf8')).toContain('dev.vanam.cuneva.MainActivity$SystemBars')
  })
})
