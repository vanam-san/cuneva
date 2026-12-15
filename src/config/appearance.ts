export const THEME_MODES = ['light', 'dark', 'system'] as const
export type ThemeMode = (typeof THEME_MODES)[number]

/** Keep in sync with src/styles/accents.css. */
export const ACCENTS = [
  { id: 'indigo', label: 'Indigo', swatch: 'oklch(0.51 0.23 277)' },
  { id: 'blue', label: 'Blue', swatch: 'oklch(0.55 0.21 255)' },
  { id: 'violet', label: 'Violet', swatch: 'oklch(0.54 0.25 293)' },
  { id: 'rose', label: 'Rose', swatch: 'oklch(0.59 0.22 12)' },
  { id: 'orange', label: 'Orange', swatch: 'oklch(0.65 0.19 45)' },
  { id: 'green', label: 'Green', swatch: 'oklch(0.56 0.15 150)' },
  { id: 'teal', label: 'Teal', swatch: 'oklch(0.56 0.11 190)' },
  { id: 'zinc', label: 'Zinc', swatch: 'oklch(0.27 0.006 286)' },
] as const
export type AccentId = (typeof ACCENTS)[number]['id']

/** Border radius presets in rem. */
export const RADII = [0, 0.3, 0.5, 0.625, 0.75, 1] as const

export interface AppearancePreferences {
  mode: ThemeMode
  accent: AccentId
  radius: number
  sidebarOpen: boolean
}

export const DEFAULT_APPEARANCE: AppearancePreferences = {
  mode: 'system',
  accent: 'indigo',
  radius: 0.625,
  sidebarOpen: true,
}

/** localStorage key; also read by the pre-paint script in index.html. */
export const APPEARANCE_STORAGE_KEY = 'uitemplate:appearance'

export function isThemeMode(value: unknown): value is ThemeMode {
  return typeof value === 'string' && (THEME_MODES as readonly string[]).includes(value)
}

export function isAccentId(value: unknown): value is AccentId {
  return typeof value === 'string' && ACCENTS.some((a) => a.id === value)
}

/** Validate untrusted persisted data, falling back to defaults field by field. */
export function sanitizeAppearance(raw: unknown): AppearancePreferences {
  const value = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>
  const radius = typeof value.radius === 'number' && value.radius >= 0 && value.radius <= 1.5
    ? value.radius
    : DEFAULT_APPEARANCE.radius
  return {
    mode: isThemeMode(value.mode) ? value.mode : DEFAULT_APPEARANCE.mode,
    accent: isAccentId(value.accent) ? value.accent : DEFAULT_APPEARANCE.accent,
    radius,
    sidebarOpen:
      typeof value.sidebarOpen === 'boolean' ? value.sidebarOpen : DEFAULT_APPEARANCE.sidebarOpen,
  }
}
