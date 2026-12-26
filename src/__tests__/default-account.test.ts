import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import TransactionEditor from '@/components/ledger/TransactionEditor.vue'
import { DEFAULT_SETTINGS, sanitizeSettings } from '@/config/settings'
import GeneralSettings from '@/pages/settings/GeneralSettings.vue'
import type { Transaction } from '@/services/ledger'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'
import { chooseOption, openOptions, selectField } from './selectHelpers'

const account = (name: string) => ledger.accountCreate({ name, type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })

/** The text of an account field in a transaction form opened with `props`. */
async function accountShown(props: { defaultAccountId?: string; transaction?: Transaction } = {}, field = 'tx-account') {
  const editor = mount(TransactionEditor, { props: { open: true, ...props }, attachTo: document.body })
  await flushPromises()
  if (field === 'tx-to-account') {
    ;[...document.body.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === 'Transfer')!.click()
    await flushPromises()
  }
  const text = selectField(field)!.textContent!.trim()
  editor.unmount()
  document.body.innerHTML = ''
  return text
}

describe('default account for new transactions', () => {
  beforeEach(() => {
    localStorage.clear()
    __resetPreviewLedger()
    setActivePinia(createPinia())
  })
  afterEach(() => {
    vi.restoreAllMocks()
    document.body.innerHTML = ''
  })

  it('validates the stored account', () => {
    expect(DEFAULT_SETTINGS.defaultAccountId).toBe('')
    expect(sanitizeSettings({}).defaultAccountId).toBe('')
    expect(sanitizeSettings({ defaultAccountId: 7 }).defaultAccountId).toBe('')
    expect(sanitizeSettings({ defaultAccountId: 'abc' }).defaultAccountId).toBe('abc')
  })

  it('starts a new transaction on the chosen account, else on the first one', async () => {
    await account('Cash')
    const bank = await account('Bank')
    await useLedgerStore().load(true)
    expect(await accountShown()).toContain('Cash')
    useSettingsStore().settings.defaultAccountId = bank.id
    expect(await accountShown()).toContain('Bank')
    // The other side of a transfer is never the same account.
    expect(await accountShown({}, 'tx-to-account')).toContain('Cash')
  })

  it('keeps the account of the page it is added from, and of a transaction being edited', async () => {
    const cash = await account('Cash')
    const bank = await account('Bank')
    const tx = await ledger.transactionCreate({ accountId: cash.id, date: '2026-01-02', amount: -100 })
    await useLedgerStore().load(true)
    useSettingsStore().settings.defaultAccountId = bank.id
    expect(await accountShown({ defaultAccountId: cash.id })).toContain('Cash')
    expect(await accountShown({ transaction: tx })).toContain('Cash')
  })

  it('falls back to the first open account while the chosen one is archived, and after it is deleted', async () => {
    const cash = await account('Cash')
    const bank = await account('Bank')
    const store = useLedgerStore()
    useSettingsStore().settings.defaultAccountId = bank.id
    await store.load(true)
    expect(store.defaultAccountId).toBe(bank.id)
    await ledger.accountSetArchived(bank.id, true)
    await store.load(true)
    expect(store.defaultAccountId).toBe(cash.id)
    expect(store.chosenAccountId).toBe('')
    await ledger.accountSetArchived(bank.id, false)
    await store.load(true)
    expect(store.defaultAccountId).toBe(bank.id)
    await ledger.accountDelete(bank.id)
    await store.load(true)
    expect(store.defaultAccountId).toBe(cash.id)
  })

  it('is chosen and cleared in Settings › General, from the open accounts only', async () => {
    await account('Cash')
    const bank = await account('Bank')
    const old = await account('Old card')
    await ledger.accountSetArchived(old.id, true)
    const page = mount(GeneralSettings, { attachTo: document.body })
    await flushPromises()
    expect(selectField('default-account')!.textContent).toContain('First account in the list')
    selectField('default-account')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    await flushPromises()
    expect(openOptions().map((o) => o.textContent?.trim())).toEqual(['First account in the list', 'Cash', 'Bank'])
    openOptions()[2]!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    await flushPromises()
    expect(useSettingsStore().settings.defaultAccountId).toBe(bank.id)
    expect(selectField('default-account')!.textContent).toContain('Bank')
    await chooseOption('default-account', 'First account in the list')
    expect(useSettingsStore().settings.defaultAccountId).toBe('')
    page.unmount()
  })

  it('says when there is no account to choose', async () => {
    const page = mount(GeneralSettings, { attachTo: document.body })
    await flushPromises()
    expect(selectField('default-account')).toBeNull()
    expect(page.text()).toContain('Add an account first')
    page.unmount()
  })

  it('offers to try again when the accounts cannot be loaded', async () => {
    await account('Cash')
    vi.spyOn(ledger, 'accountList').mockRejectedValueOnce(new Error('disk error'))
    const page = mount(GeneralSettings, { attachTo: document.body })
    await flushPromises()
    expect(page.get('[role="alert"]').text()).toContain('disk error')
    await page.findAll('button').find((b) => b.text() === 'Try again')!.trigger('click')
    await flushPromises()
    expect(selectField('default-account')).not.toBeNull()
    page.unmount()
  })
})
