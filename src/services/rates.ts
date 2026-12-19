import { invoke } from '@tauri-apps/api/core'
import { pickLocation } from '@/services/native'
import { locationName, type DateOrder, type PickedStatement, type Skipped, type TextEncoding } from '@/services/statements'

/**
 * Exchange-rate import from a CSV file picked by hand, mirroring `src-tauri/src/import/rates.rs`.
 * Nothing is fetched: the user downloads a reference-rate file (RBI, ECB or a list of their own)
 * and opens it. Rust reads the file from the picker's location. Needs the Android app; the
 * browser preview has no file parser.
 */

export type RateLayout = 'list' | 'perUnit' | 'cross'

export const RATE_LAYOUT_LABEL: Record<RateLayout, string> = {
  list: 'A list: date, currency, rate',
  perUnit: 'A column per currency, in rupees (RBI layout)',
  cross: 'A column per currency, against another currency (ECB layout)',
}

export interface RateImportOptions {
  layout?: RateLayout | null
  dateOrder?: DateOrder | null
  /** Cross layout: what the columns are quoted against. Default EUR. */
  quoteCurrency?: string | null
  /** Per-unit layout: currency → units per value (1 or 100). */
  units?: Record<string, number>
  /** Also import currencies that are switched off (they are switched on). */
  includeDisabled?: boolean
}

export type RateChange = 'new' | 'replaces' | 'same'

export interface RateRow {
  currency: string
  date: string
  rate: string
  change: RateChange
  previous: string | null
}

export interface CurrencyCount {
  currency: string
  count: number
  units: number
  firstDate: string
  lastDate: string
}

export interface RateImportPreview {
  layout: RateLayout
  dateOrder: DateOrder
  encoding: TextEncoding
  baseCurrency: string
  quoteCurrency: string | null
  total: number
  newCount: number
  replaceCount: number
  sameCount: number
  currencies: CurrencyCount[]
  rows: RateRow[]
  skipped: Skipped[]
  skippedCount: number
  notEnabled: string[]
  unknown: string[]
}

export interface RateImportResult {
  added: number
  replaced: number
  unchanged: number
  enabled: string[]
}

export async function chooseRateFile(): Promise<PickedStatement | null> {
  const location = await pickLocation([{ name: 'Exchange rates', extensions: ['csv', 'txt'] }])
  return location ? { location, fileName: locationName(location) } : null
}

export const rateImportApi = {
  preview: (file: PickedStatement, options: RateImportOptions): Promise<RateImportPreview> =>
    invoke('rate_import_preview', { location: file.location, options }),
  commit: (file: PickedStatement, options: RateImportOptions): Promise<RateImportResult> =>
    invoke('rate_import_commit', { location: file.location, options, fileName: file.fileName }),
}
