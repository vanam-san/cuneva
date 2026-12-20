import { readFileSync } from 'node:fs'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { createMemoryHistory, createRouter } from 'vue-router'
import ConfirmDialog from '@/components/shared/ConfirmDialog.vue'
import { confirmState, settleConfirm, useConfirm } from '@/composables/useConfirm'
import ImportPage from '@/pages/import/ImportPage.vue'
import TransactionsPage from '@/pages/transactions/TransactionsPage.vue'
import { buildRoutes } from '@/router/routes'
import { __resetPreviewLedger, previewLedger } from '@/services/ledger/preview'
import { exportFileName, locationName, TEMPLATE_COLUMNS, type ImportBatch, type ImportPreview } from '@/services/statements'

type Call = { cmd: string; args: Record<string, unknown> }

const ACCOUNT = {
  id: '0193b3c4-0000-7000-8000-00000000000a',
  name: 'Savings',
  type: 'savings',
  currency: 'INR',
  onBudget: true,
  openingBalance: 0,
  openingDate: '2026-01-01',
  archived: false,
  sortOrder: 0,
  notes: '',
}

const PREVIEW: ImportPreview = {
  format: 'csv',
  encoding: 'utf8',
  fileName: 'april.csv',
  csv: {
    delimiter: ',',
    headerRow: 0,
    hasHeader: true,
    columns: 3,
    headers: ['Date', 'Narration', 'Amount'],
    sample: [['01/04/26', 'SWIGGY', '-456.00']],
    mapping: { date: 0, notes: 1, amount: 2, headers: ['Date', 'Narration', 'Amount'] },
    mappingSource: 'guessed',
  },
  dateOrder: 'dmy',
  dateOrders: ['dmy'],
  decimal: 'dot',
  fileCurrency: null,
  accountCurrency: 'INR',
  currencyDecimals: 2,
  currencyMismatch: false,
  rows: [
    { index: 0, line: 2, date: '2026-04-01', amount: -45600, payee: null, notes: 'SWIGGY', status: 'new', matchDate: null, currency: null, include: true, categoryId: null, tagIds: [], rulePayeeId: null, ruleCategoryId: null, ruleTagIds: [], ruleNames: [] },
    { index: 1, line: 3, date: '2026-04-02', amount: 12500000, payee: null, notes: 'SALARY', status: 'duplicate', matchDate: null, currency: null, include: false, categoryId: null, tagIds: [], rulePayeeId: null, ruleCategoryId: null, ruleTagIds: [], ruleNames: [] },
    { index: 2, line: 4, date: '2026-04-03', amount: -500000, payee: null, notes: 'ATM', status: 'possible', matchDate: '2026-04-02', currency: null, include: false, categoryId: null, tagIds: [], rulePayeeId: null, ruleCategoryId: null, ruleTagIds: [], ruleNames: [] },
  ],
  skipped: [{ line: 9, reason: 'no amount' }],
  warnings: [],
  newCount: 1,
  duplicateCount: 1,
  possibleCount: 1,
  unknownCategories: [],
  unknownTags: [],
}

function backend(preview: ImportPreview = PREVIEW) {
  const calls: Call[] = []
  const batches: ImportBatch[] = []
  let undoTries = 0
  mockIPC((cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>
    calls.push({ cmd, args })
    switch (cmd) {
      case 'account_list':
        return [ACCOUNT]
      case 'balance_accounts':
        return [{ accountId: ACCOUNT.id, currency: 'INR', balance: 0, clearedBalance: 0, transactionCount: 0 }]
      case 'balance_totals':
      case 'category_tree':
      case 'payee_list':
      case 'tag_list':
        return []
      case 'currency_list':
        return [{ code: 'INR', name: 'Indian Rupee', symbol: '₹', decimals: 2, enabled: true, isBase: true }]
      case 'import_batch_list':
        return batches.map((b) => ({ ...b }))
      case 'plugin:dialog|open':
        return 'content://com.android.providers.downloads.documents/document/april.csv'
      case 'import_preview':
        return preview
      case 'plugin:dialog|save':
        return 'content://com.android.providers.downloads.documents/document/template.csv'
      case 'import_csv_template':
        return null
      case 'import_commit': {
        const include = args.include as number[]
        batches.push({ id: 'batch-1', accountId: ACCOUNT.id, source: 'csv', fileName: 'april.csv', rowCount: include.length, createdAt: '2026-12-17T08:00:00Z', undoneAt: null, remaining: include.length })
        return { batchId: 'batch-1', imported: include.length, payeesCreated: 0, rulesApplied: 0 }
      }
      case 'import_undo':
        undoTries++
        if (!args.confirmReconciled) return { deleted: 0, needsConfirmation: 1 }
        batches[0] = { ...batches[0]!, undoneAt: '2026-12-17T09:00:00Z', remaining: 0 }
        return { deleted: 2, needsConfirmation: null }
      case 'plugin:log|log':
        return null
      default:
        throw new Error(`unexpected command ${cmd} (${undoTries})`)
    }
  })
  return { calls }
}

/** Let chained loads (ledger refresh, then history) finish. */
async function settle() {
  for (let i = 0; i < 5; i++) await flushPromises()
}

const buttonWith = (text: string) => [...document.body.querySelectorAll('button')].find((b) => b.textContent?.includes(text)) as HTMLButtonElement | undefined

async function answerConfirm(ok: boolean) {
  await flushPromises()
  expect(confirmState.open).toBe(true)
  settleConfirm(ok)
  await flushPromises()
}

beforeEach(() => setActivePinia(createPinia()))
afterEach(() => {
  clearMocks()
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__
  document.body.innerHTML = ''
})

describe('statement import page', () => {
  it('previews, imports the chosen rows and undoes the batch', async () => {
    const { calls } = backend()
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/import')
    const page = mount(ImportPage, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()

    buttonWith('Choose a statement file')!.click()
    await flushPromises()
    const previewCall = calls.find((c) => c.cmd === 'import_preview')!
    expect(previewCall.args).toMatchObject({ accountId: ACCOUNT.id, fileName: 'april.csv', options: {} })
    expect(document.body.textContent).toContain('1 new · 1 already imported · 1 possible duplicate')
    expect(document.body.textContent).toContain('Line 9: no amount')
    expect(buttonWith('Import 1')).toBeTruthy()

    // Possible duplicates are left out until chosen.
    buttonWith('Include all possible duplicates')!.click()
    await flushPromises()
    buttonWith('Import 2')!.click()
    await settle()
    expect(calls.find((c) => c.cmd === 'import_commit')!.args).toMatchObject({ include: [0, 2], accountId: ACCOUNT.id })
    expect(document.body.textContent).toContain('2 imported')

    // Undo asks once, then again because a row is reconciled.
    buttonWith('Undo')!.click()
    await answerConfirm(true)
    await answerConfirm(true)
    await settle()
    const undos = calls.filter((c) => c.cmd === 'import_undo').map((c) => c.args.confirmReconciled)
    expect(undos).toEqual([false, true])
    expect(document.body.textContent).toContain('Undone')
    page.unmount()
  })

  it('changing a CSV column asks for a new preview with that mapping', async () => {
    const { calls } = backend()
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/import')
    const page = mount(ImportPage, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    buttonWith('Choose a statement file')!.click()
    await flushPromises()
    const payee = document.getElementById('col-payee') as HTMLSelectElement
    payee.value = '1'
    payee.dispatchEvent(new Event('change'))
    await flushPromises()
    const last = calls.filter((c) => c.cmd === 'import_preview').pop()!
    expect((last.args.options as { csv: Record<string, unknown> }).csv).toMatchObject({ date: 0, amount: 2, payee: 1 })
    page.unmount()
  })

  it('saves the CSV template where the user chooses', async () => {
    const { calls } = backend()
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/import')
    const page = mount(ImportPage, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    expect(document.body.textContent).toContain('Date, Payee, Category, Amount, Currency, Notes, Tags, Reference')
    buttonWith('Save the CSV template')!.click()
    await settle()
    const save = calls.find((c) => c.cmd === 'plugin:dialog|save')!
    expect(JSON.stringify(save.args)).toContain('Cuneva_import_template.csv')
    expect(calls.find((c) => c.cmd === 'import_csv_template')!.args).toEqual({
      target: 'content://com.android.providers.downloads.documents/document/template.csv',
    })
    page.unmount()
  })

  it('offers category, tags and cleared columns and names what Cuneva does not have', async () => {
    const { calls } = backend({ ...PREVIEW, unknownCategories: ['Pets'], unknownTags: ['trip', 'work'] })
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/import')
    const page = mount(ImportPage, { global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    buttonWith('Choose a statement file')!.click()
    await flushPromises()
    for (const field of ['category', 'tags', 'cleared']) {
      const select = document.getElementById(`col-${field}`) as HTMLSelectElement
      expect(select, field).toBeTruthy()
      expect(document.querySelector(`label[for="col-${field}"]`), field).toBeTruthy()
    }
    expect(document.body.textContent).toContain('Some names are not in Cuneva')
    expect(document.body.textContent).toContain('Categories: Pets.')
    expect(document.body.textContent).toContain('Tags: trip, work.')
    const tags = document.getElementById('col-tags') as HTMLSelectElement
    tags.value = '1'
    tags.dispatchEvent(new Event('change'))
    await flushPromises()
    const last = calls.filter((c) => c.cmd === 'import_preview').pop()!
    expect((last.args.options as { csv: Record<string, unknown> }).csv).toMatchObject({ tags: 1 })
    page.unmount()
  })
})

describe('statement helpers', () => {
  it('names files and locations for people', () => {
    expect(exportFileName('xlsx', new Date(2026, 11, 17))).toBe('Cuneva_transactions_2026-12-17.xlsx')
    expect(locationName('content://x/document/primary%3ADownload%2FHDFC%20April.csv')).toBe('HDFC April.csv')
    expect(locationName('content://com.android.providers.downloads.documents/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2Fin-bank.csv')).toBe('in-bank.csv')
    expect(locationName('content://x/document/msf%3A21')).toBe('msf:21')
    expect(locationName('/home/me/stmt.ofx')).toBe('stmt.ofx')
  })

  it('lists the same template columns as the Rust template', () => {
    const rust = readFileSync('src-tauri/src/import/csv.rs', 'utf8')
    const block = rust.match(/TEMPLATE_HEADER: \[&str; \d+\] = \[([^\]]+)\]/)![1]!
    const columns = [...block.matchAll(/"([^"]+)"/g)].map((m) => m[1])
    expect(columns).toEqual([...TEMPLATE_COLUMNS])
  })

  it('invokes only commands the Rust side registers', () => {
    const build = readFileSync('src-tauri/build.rs', 'utf8')
    const registered = new Set([...build.matchAll(/^\s+"([a-z_]+)",$/gm)].map((m) => m[1]!))
    const source = readFileSync('src/services/statements.ts', 'utf8')
    const invoked = [...source.matchAll(/invoke(?:<[^>]+>)?\('([a-z_]+)'/g)].map((m) => m[1]!)
    expect(invoked.sort()).toEqual(['import_batch_list', 'import_commit', 'import_csv_template', 'import_preview', 'import_undo', 'report_export', 'transaction_export'])
    for (const command of invoked) expect(registered, command).toContain(command)
    const capabilities = readFileSync('src-tauri/capabilities/default.json', 'utf8')
    for (const command of invoked) expect(capabilities).toContain(`allow-${command.replace(/_/g, '-')}`)
  })
})

describe('transactions page (preview data)', () => {
  beforeEach(() => __resetPreviewLedger())

  it('shows the totals of what the filters match', async () => {
    const cash = await previewLedger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    await previewLedger.transactionCreate({ accountId: cash.id, date: '2026-03-01', amount: -12345 })
    await previewLedger.transactionCreate({ accountId: cash.id, date: '2026-03-02', amount: 50000 })
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/transactions')
    const main = document.createElement('div')
    main.id = 'main-content'
    document.body.appendChild(main)
    const page = mount(TransactionsPage, { global: { plugins: [router] }, attachTo: main })
    await flushPromises()
    const text = main.textContent ?? ''
    expect(text).toContain('Preview data')
    expect(text).toContain('2 transactions')
    expect(text).toMatch(/In\s*₹500\.00/)
    expect(text).toMatch(/Out\s*-₹123\.45|Out\s*−₹123\.45/)
    page.unmount()
  })
})

describe('confirmation dialog', () => {
  async function ask(answer: (dialog: Element) => void) {
    const host = mount(ConfirmDialog, { attachTo: document.body })
    const confirm = useConfirm()
    const result = confirm({ title: 'Undo the import?', confirmLabel: 'Undo import' })
    await flushPromises()
    const dialog = document.body.querySelector('[role=alertdialog]')!
    expect(dialog.textContent).toContain('Undo the import?')
    answer(dialog)
    const ok = await result
    await flushPromises()
    host.unmount()
    return ok
  }
  const button = (dialog: Element, text: string) => [...dialog.querySelectorAll('button')].find((b) => b.textContent?.includes(text))!

  it('the confirm button answers yes', async () => {
    expect(await ask((d) => button(d, 'Undo import').click())).toBe(true)
  })

  it('cancel and Escape answer no', async () => {
    expect(await ask((d) => button(d, 'Cancel').click())).toBe(false)
    expect(await ask((d) => d.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })))).toBe(false)
  })
})
