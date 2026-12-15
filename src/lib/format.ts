import { useSettingsStore } from '@/stores/settings'

function locale(): string {
  try {
    return useSettingsStore().locale
  } catch {
    return 'en-US'
  }
}

export const formatCurrency = (value: number, currency = 'USD', compact = false) =>
  new Intl.NumberFormat(locale(), {
    style: 'currency',
    currency,
    notation: compact ? 'compact' : 'standard',
    maximumFractionDigits: compact ? 1 : 0,
  }).format(value)

export const formatNumber = (value: number, compact = false) =>
  new Intl.NumberFormat(locale(), { notation: compact ? 'compact' : 'standard', maximumFractionDigits: 1 }).format(value)

export const formatPercent = (value: number, digits = 1) =>
  new Intl.NumberFormat(locale(), { style: 'percent', maximumFractionDigits: digits, signDisplay: 'exceptZero' }).format(value)

export const formatDate = (value: Date | string | number, options: Intl.DateTimeFormatOptions = { dateStyle: 'medium' }) =>
  new Intl.DateTimeFormat(locale(), options).format(new Date(value))

export const formatBytes = (bytes: number) => {
  if (bytes < 1024) return `${bytes} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let value = bytes / 1024
  let i = 0
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024
    i++
  }
  return `${value.toFixed(value < 10 ? 1 : 0)} ${units[i]}`
}
