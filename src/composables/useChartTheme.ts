import { computed } from 'vue'
import { PALETTES, type PaletteId } from '@/lib/echarts'
import { cssVarColor, withAlpha } from '@/lib/cssColor'
import { useAppearanceStore } from '@/stores/appearance'

export interface ChartTheme {
  dark: boolean
  palette: string[]
  text: string
  muted: string
  border: string
  background: string
  primary: string
}

function monoScale(hex: string): string[] {
  return [1, 0.82, 0.66, 0.5, 0.36, 0.24, 0.14].map((a) => withAlpha(hex, a))
}

/** Chart colours derived from the live design tokens; recomputed on theme/accent change. */
export function useChartTheme(palette: () => PaletteId = () => 'theme') {
  const appearance = useAppearanceStore()
  return computed<ChartTheme>(() => {
    // Dependencies so the computed re-evaluates when appearance changes.
    void appearance.accent
    const dark = appearance.isDark
    const primary = cssVarColor('--primary')
    const themeColors = ['--chart-1', '--chart-2', '--chart-3', '--chart-4', '--chart-5'].map((v) => cssVarColor(v))
    const id = palette()
    const colors =
      id === 'theme'
        ? [...themeColors, '#a855f7', '#ec4899']
        : id === 'mono'
          ? monoScale(primary)
          : [...PALETTES[id].colors]
    return {
      dark,
      palette: colors,
      text: cssVarColor('--foreground'),
      muted: cssVarColor('--muted-foreground'),
      border: cssVarColor('--border'),
      background: cssVarColor('--card'),
      primary,
    }
  })
}
