export const LOCALES = [
  { id: 'en-US', label: 'English (United States)' },
  { id: 'en-GB', label: 'English (United Kingdom)' },
  { id: 'de-DE', label: 'Deutsch (Deutschland)' },
  { id: 'fr-FR', label: 'Français (France)' },
  { id: 'es-ES', label: 'Español (España)' },
  { id: 'hi-IN', label: 'हिन्दी (भारत)' },
  { id: 'ja-JP', label: '日本語 (日本)' },
] as const
export type LocaleId = (typeof LOCALES)[number]['id']

export const START_PAGES = [
  { path: '/', label: 'Dashboard' },
  { path: '/transactions', label: 'Transactions' },
  { path: '/accounts', label: 'Accounts' },
  { path: '/budget', label: 'Budget' },
  { path: '/reports', label: 'Reports' },
] as const

export type MotionPreference = 'system' | 'reduce' | 'full'

export interface AppSettings {
  locale: LocaleId
  weekStartsOn: 0 | 1
  timeFormat: '12h' | '24h'
  startPage: string
  motion: MotionPreference
  confirmDeletes: boolean
}

export const SETTINGS_STORAGE_KEY = 'cuneva:settings'

export const DEFAULT_SETTINGS: AppSettings = {
  locale: 'en-US',
  weekStartsOn: 1,
  timeFormat: '24h',
  startPage: '/',
  motion: 'system',
  confirmDeletes: true,
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)

/** Validate persisted settings field by field; unknown or invalid values fall back to defaults. */
export function sanitizeSettings(raw: unknown): AppSettings {
  const v = isObject(raw) ? raw : {}
  const d = DEFAULT_SETTINGS
  const bool = (value: unknown, fallback: boolean) => (typeof value === 'boolean' ? value : fallback)
  return {
    locale: LOCALES.some((l) => l.id === v.locale) ? (v.locale as LocaleId) : d.locale,
    weekStartsOn: v.weekStartsOn === 0 || v.weekStartsOn === 1 ? v.weekStartsOn : d.weekStartsOn,
    timeFormat: v.timeFormat === '12h' || v.timeFormat === '24h' ? v.timeFormat : d.timeFormat,
    startPage: START_PAGES.some((p) => p.path === v.startPage) ? (v.startPage as string) : d.startPage,
    motion: v.motion === 'reduce' || v.motion === 'full' || v.motion === 'system' ? v.motion : d.motion,
    confirmDeletes: bool(v.confirmDeletes, d.confirmDeletes),
  }
}
