import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import AccountDialog from '@/components/ledger/AccountDialog.vue'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { useLedgerStore } from '@/stores/ledger'
import { chooseOption } from './selectHelpers'

const base = { currency: 'INR', openingDate: '2026-01-01' }

describe('emergency fund account', () => {
  beforeEach(async () => {
    __resetPreviewLedger()
    setActivePinia(createPinia())
    await useLedgerStore().load(true)
  })
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('counts in net worth but never in To budget', async () => {
    await ledger.accountCreate({ ...base, name: 'Bank', type: 'checking', onBudget: true, openingBalance: 1000000 })
    const before = (await ledger.budgetView('2026-01')).toBudget
    await expect(ledger.accountCreate({ ...base, name: 'Runway', type: 'emergency_fund', onBudget: true, openingBalance: 5000000 })).rejects.toThrow('out of the budget')
    const fund = await ledger.accountCreate({ ...base, name: 'Runway', type: 'emergency_fund', onBudget: false, openingBalance: 5000000 })
    expect((await ledger.budgetView('2026-01')).toBudget).toBe(before)
    const store = useLedgerStore()
    await store.load(true)
    expect(store.totals.find((t) => t.currency === 'INR')!.net).toBe(6000000)
    await expect(ledger.accountUpdate(fund.id, { ...base, name: 'Runway', type: 'emergency_fund', onBudget: true })).rejects.toThrow('out of the budget')
  })

  it('switches the budget off and locks it in the form', async () => {
    const dialog = mount(AccountDialog, { props: { open: true }, attachTo: document.body })
    await flushPromises()
    const budget = () => document.getElementById('acc-budget') as HTMLButtonElement
    expect(budget().getAttribute('aria-checked')).toBe('true')
    await chooseOption('acc-type', 'Emergency fund / runway')
    expect(budget().getAttribute('aria-checked')).toBe('false')
    expect(budget().disabled).toBe(true)
    await chooseOption('acc-type', 'Bank (savings)')
    expect(budget().getAttribute('aria-checked')).toBe('true')
    expect(budget().disabled).toBe(false)
    await chooseOption('acc-type', 'Emergency fund / runway')
    const name = document.getElementById('acc-name') as HTMLInputElement
    name.value = 'Runway'
    name.dispatchEvent(new Event('input'))
    await flushPromises()
    document.getElementById('account-form')!.dispatchEvent(new Event('submit'))
    await flushPromises()
    expect(document.querySelector('[role="alert"]')?.textContent).toBeUndefined()
    expect((await ledger.accountList(true))[0]).toMatchObject({ name: 'Runway', type: 'emergency_fund', onBudget: false })
    dialog.unmount()
  })
})
