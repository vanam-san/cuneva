import { invoke } from '@tauri-apps/api/core'
import { pickLocation, saveLocation } from '@/services/native'
import type { ClearedState, Minor, TransactionFilter } from '@/services/ledger'

/**
 * Bank statement import and transaction export, mirroring `src-tauri/src/import` and
 * `src-tauri/src/export`. Files are read and written by Rust from the location a system dialog
 * returned; their contents never cross the IPC bridge. Both need the Android app: the browser
 * preview has no parsers.
 */

export type StatementFormat = 'csv' | 'ofx' | 'qif' | 'camt053' | 'mt940'
export type DateOrder = 'dmy' | 'mdy' | 'ymd'
export type DecimalSep = 'dot' | 'comma'
export type TextEncoding = 'utf8' | 'utf16le' | 'utf16be' | 'windows1252'
export type ExportFormat = 'csv' | 'xlsx' | 'json'

export const FORMAT_LABEL: Record<StatementFormat, string> = {
  csv: 'CSV',
  ofx: 'OFX / QFX',
  qif: 'QIF',
  camt053: 'CAMT.053 (ISO 20022)',
  mt940: 'MT940 (SWIFT)',
}

export const DATE_ORDER_LABEL: Record<DateOrder, string> = {
  dmy: 'Day / month / year',
  mdy: 'Month / day / year',
  ymd: 'Year / month / day',
}

export const DECIMAL_LABEL: Record<DecimalSep, string> = {
  dot: '1,234.56 (decimal point)',
  comma: '1.234,56 (decimal comma)',
}

export const ENCODING_LABEL: Record<TextEncoding, string> = {
  utf8: 'UTF-8',
  utf16le: 'UTF-16',
  utf16be: 'UTF-16 (big-endian)',
  windows1252: 'Windows-1252',
}

/** Column indexes (0-based) of a CSV file; `null` means "not in this file". */
export interface CsvMapping {
  delimiter?: string | null
  headerRow?: number | null
  noHeader?: boolean
  date?: number | null
  amount?: number | null
  debit?: number | null
  credit?: number | null
  direction?: number | null
  payee?: number | null
  notes?: number | null
  reference?: number | null
  currency?: number | null
  category?: number | null
  tags?: number | null
  cleared?: number | null
  /** Rows for another account are skipped (a Cuneva export). */
  account?: number | null
  /** Transfer rows are skipped (a Cuneva export). */
  transfer?: number | null
  /** Split parts are skipped (a Cuneva export). */
  split?: number | null
  headers?: string[]
}

export type CsvField =
  | 'date'
  | 'amount'
  | 'debit'
  | 'credit'
  | 'direction'
  | 'payee'
  | 'notes'
  | 'reference'
  | 'currency'
  | 'category'
  | 'tags'
  | 'cleared'

export const CSV_FIELDS: { field: CsvField; label: string; hint: string }[] = [
  { field: 'date', label: 'Date', hint: 'Required' },
  { field: 'amount', label: 'Amount', hint: 'Signed amount, or use money out / money in' },
  { field: 'debit', label: 'Money out', hint: 'Withdrawal or debit column' },
  { field: 'credit', label: 'Money in', hint: 'Deposit or credit column' },
  { field: 'direction', label: 'Debit/credit marker', hint: 'A column saying DR/CR, S/H or similar' },
  { field: 'payee', label: 'Payee', hint: 'Merchant or counterparty' },
  { field: 'notes', label: 'Description', hint: 'Narration or memo' },
  { field: 'reference', label: 'Reference', hint: 'The bank’s id for the row: best duplicate detection' },
  { field: 'currency', label: 'Currency', hint: 'Rows in another currency are flagged' },
  { field: 'category', label: 'Category', hint: 'A category name, or Group: Category' },
  { field: 'tags', label: 'Tags', hint: 'Tag names separated by , or ;' },
  { field: 'cleared', label: 'Cleared', hint: 'cleared / uncleared, or yes / no' },
]

export interface CsvInfo {
  delimiter: string
  headerRow: number
  hasHeader: boolean
  columns: number
  headers: string[]
  sample: string[][]
  mapping: CsvMapping
  mappingSource: 'chosen' | 'saved' | 'guessed'
}

export interface ImportOptions {
  format?: StatementFormat | null
  dateOrder?: DateOrder | null
  decimal?: DecimalSep | null
  csv?: CsvMapping | null
  /** Flip every sign (a card statement that lists purchases as positive). */
  invert?: boolean
}

export type RowStatus = 'new' | 'duplicate' | 'possible' | 'otherCurrency'

export interface PreviewRow {
  index: number
  line: number
  date: string
  amount: Minor
  payee: string | null
  notes: string
  status: RowStatus
  matchDate: string | null
  currency: string | null
  include: boolean
  /** The file's category and tags, where Cuneva has them. */
  categoryId: string | null
  tagIds: string[]
  /** What the rules set on this line: a payee, a category, tags, and which rules. */
  rulePayeeId: string | null
  ruleCategoryId: string | null
  ruleTagIds: string[]
  ruleNames: string[]
}

export interface Skipped {
  line: number
  reason: string
}

export interface ImportPreview {
  format: StatementFormat
  encoding: TextEncoding
  fileName: string
  csv: CsvInfo | null
  dateOrder: DateOrder
  dateOrders: DateOrder[]
  decimal: DecimalSep
  fileCurrency: string | null
  accountCurrency: string
  currencyDecimals: number
  currencyMismatch: boolean
  rows: PreviewRow[]
  skipped: Skipped[]
  warnings: string[]
  newCount: number
  duplicateCount: number
  possibleCount: number
  /** Names in the file that Cuneva does not have: rows import without them. */
  unknownCategories: string[]
  unknownTags: string[]
}

export interface ImportResult {
  batchId: string
  imported: number
  payeesCreated: number
  /** Imported lines a rule changed. */
  rulesApplied: number
}

export interface UndoResult {
  deleted: number
  /** Set when the batch has reconciled rows: undo again with confirmation. */
  needsConfirmation: number | null
}

export interface ImportBatch {
  id: string
  accountId: string
  source: StatementFormat
  fileName: string
  rowCount: number
  createdAt: string
  undoneAt: string | null
  /** Rows of the batch still in the ledger. */
  remaining: number
}

export interface PickedStatement {
  location: string
  fileName: string
}

/** The last path segment of a picked location, decoded, for display only. */
/** The file name to show for a picked location. Android document ids such as
 * `raw:/storage/…/April.csv` or `primary:Download/April.csv` keep folders once decoded. */
export function locationName(location: string): string {
  const last = location.split(/[\\/]/).filter(Boolean).pop() ?? location
  let decoded = last
  try {
    decoded = decodeURIComponent(last)
  } catch {
    /* keep it as it is */
  }
  return decoded.split('/').filter(Boolean).pop() ?? decoded
}

export async function chooseStatement(): Promise<PickedStatement | null> {
  const location = await pickLocation([{ name: 'Bank statements', extensions: ['csv', 'txt', 'ofx', 'qfx', 'qif', 'xml', 'sta', 'mt940', '940'] }])
  return location ? { location, fileName: locationName(location) } : null
}

export const statementApi = {
  preview: (file: PickedStatement, accountId: string, options: ImportOptions): Promise<ImportPreview> =>
    invoke('import_preview', { location: file.location, accountId, options, fileName: file.fileName }),
  commit: (file: PickedStatement, accountId: string, options: ImportOptions, include: number[]): Promise<ImportResult> =>
    invoke('import_commit', { location: file.location, accountId, options, include, fileName: file.fileName }),
  undo: (batchId: string, confirmReconciled = false): Promise<UndoResult> => invoke('import_undo', { batchId, confirmReconciled }),
  batches: (accountId?: string | null): Promise<ImportBatch[]> => invoke('import_batch_list', { accountId: accountId ?? null }),
}

/** Columns of the CSV template, in order (`TEMPLATE_HEADER` in `src-tauri/src/import/csv.rs`). */
export const TEMPLATE_COLUMNS = ['Date', 'Payee', 'Category', 'Amount', 'Currency', 'Notes', 'Tags', 'Reference'] as const

export const TEMPLATE_FILE_NAME = 'Cuneva_import_template.csv'

/** Ask where to save, then write the CSV import template. False when cancelled. */
export async function saveCsvTemplate(): Promise<boolean> {
  const target = await saveLocation(TEMPLATE_FILE_NAME, [{ name: 'CSV', extensions: ['csv'] }])
  if (!target) return false
  await invoke('import_csv_template', { target })
  return true
}

export const EXPORT_LABEL: Record<ExportFormat, string> = {
  csv: 'CSV (spreadsheets, other apps)',
  xlsx: 'Excel workbook (.xlsx)',
  json: 'JSON (complete, for programs)',
}

const EXPORT_MIME: Record<ExportFormat, { name: string; extensions: string[] }> = {
  csv: { name: 'CSV', extensions: ['csv'] },
  xlsx: { name: 'Excel workbook', extensions: ['xlsx'] },
  json: { name: 'JSON', extensions: ['json'] },
}

export function exportFileName(format: ExportFormat, today = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, '0')
  return `Cuneva_transactions_${today.getFullYear()}-${pad(today.getMonth() + 1)}-${pad(today.getDate())}.${format}`
}

/** Ask where to save, then write every transaction matching `filter`. Null when cancelled. */
export async function exportTransactions(format: ExportFormat, filter: TransactionFilter): Promise<number | null> {
  const target = await saveLocation(exportFileName(format), [EXPORT_MIME[format]])
  if (!target) return null
  const { limit: _limit, offset: _offset, before: _before, ...rest } = filter
  return invoke<number>('transaction_export', { target, format, filter: rest })
}

export const STATUS_LABEL: Record<RowStatus, string> = {
  new: 'New',
  duplicate: 'Already imported',
  possible: 'Possible duplicate',
  otherCurrency: 'Other currency',
}

export const CLEARED_LABEL: Record<ClearedState, string> = {
  uncleared: 'Not cleared',
  cleared: 'Cleared',
  reconciled: 'Reconciled',
}

/** Views of the Reports page that can be saved as Excel (`report_export`). */
export type ReportExportView = 'spending' | 'flow' | 'cash' | 'worth' | 'trends'

/**
 * Ask where to save, then write the report's `view` for these dates as an Excel workbook
 * (Phase 8). Returns the number of rows, or null when cancelled. Android app only.
 */
export async function exportReportXlsx(view: ReportExportView, input: { from: string; to: string }, fileStem: string): Promise<number | null> {
  const target = await saveLocation(`${fileStem}.xlsx`, [EXPORT_MIME.xlsx])
  if (!target) return null
  return invoke<number>('report_export', { target, input, view })
}
