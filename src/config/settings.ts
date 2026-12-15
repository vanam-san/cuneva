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
  { path: '/components', label: 'UI Components' },
  { path: '/charts', label: 'Charts' },
  { path: '/kanban', label: 'Kanban' },
  { path: '/native', label: 'Native Playground' },
] as const

export type MotionPreference = 'system' | 'reduce' | 'full'

export interface NotificationPreferences {
  inApp: boolean
  sound: boolean
  desktop: boolean
  digest: 'off' | 'daily' | 'weekly'
  categories: Record<'builds' | 'mentions' | 'security' | 'product', boolean>
}

export interface AppSettings {
  locale: LocaleId
  weekStartsOn: 0 | 1
  timeFormat: '12h' | '24h'
  startPage: string
  motion: MotionPreference
  confirmDeletes: boolean
  notifications: NotificationPreferences
}

export const SETTINGS_STORAGE_KEY = 'uitemplate:settings'

export const DEFAULT_SETTINGS: AppSettings = {
  locale: 'en-US',
  weekStartsOn: 1,
  timeFormat: '24h',
  startPage: '/',
  motion: 'system',
  confirmDeletes: true,
  notifications: {
    inApp: true,
    sound: false,
    desktop: false,
    digest: 'weekly',
    categories: { builds: true, mentions: true, security: true, product: false },
  },
}

const isObject = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)

/** Validate persisted settings field by field; unknown or invalid values fall back to defaults. */
export function sanitizeSettings(raw: unknown): AppSettings {
  const v = isObject(raw) ? raw : {}
  const d = DEFAULT_SETTINGS
  const n = isObject(v.notifications) ? v.notifications : {}
  const c = isObject(n.categories) ? n.categories : {}
  const bool = (value: unknown, fallback: boolean) => (typeof value === 'boolean' ? value : fallback)
  return {
    locale: LOCALES.some((l) => l.id === v.locale) ? (v.locale as LocaleId) : d.locale,
    weekStartsOn: v.weekStartsOn === 0 || v.weekStartsOn === 1 ? v.weekStartsOn : d.weekStartsOn,
    timeFormat: v.timeFormat === '12h' || v.timeFormat === '24h' ? v.timeFormat : d.timeFormat,
    startPage: START_PAGES.some((p) => p.path === v.startPage) ? (v.startPage as string) : d.startPage,
    motion: v.motion === 'reduce' || v.motion === 'full' || v.motion === 'system' ? v.motion : d.motion,
    confirmDeletes: bool(v.confirmDeletes, d.confirmDeletes),
    notifications: {
      inApp: bool(n.inApp, d.notifications.inApp),
      sound: bool(n.sound, d.notifications.sound),
      desktop: bool(n.desktop, d.notifications.desktop),
      digest: n.digest === 'off' || n.digest === 'daily' || n.digest === 'weekly' ? n.digest : d.notifications.digest,
      categories: {
        builds: bool(c.builds, d.notifications.categories.builds),
        mentions: bool(c.mentions, d.notifications.categories.mentions),
        security: bool(c.security, d.notifications.categories.security),
        product: bool(c.product, d.notifications.categories.product),
      },
    },
  }
}
