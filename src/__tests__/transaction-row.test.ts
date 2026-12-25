import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import TransactionRow from '@/components/ledger/TransactionRow.vue'
import type { Transaction } from '@/services/ledger'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { useLedgerStore } from '@/stores/ledger'

const account = { type: 'checking', currency: 'INR', openingDate: '2026-01-01', onBudget: true } as const

describe('transaction row', () => {
  beforeEach(() => {
    __resetPreviewLedger()
    setActivePinia(createPinia())
  })

  it('puts a dot only between the details a row has', async () => {
    const bank = await ledger.accountCreate({ ...account, name: 'Bank' })
    const card = await ledger.accountCreate({ ...account, name: 'Card' })
    const [out] = await ledger.transferCreate({ fromAccountId: bank.id, toAccountId: card.id, date: '2026-01-05', amount: 1000 })
    const plain = await ledger.transactionCreate({ accountId: bank.id, date: '2026-01-05', amount: -1000 })
    await useLedgerStore().load(true)
    const line = (tx: Transaction, showAccount: boolean) =>
      mount(TransactionRow, { props: { tx, showAccount, selectable: false, selected: false } }).findAll('p')[1]!.text()

    expect(line(out, true)).toBe('Bank')
    expect(line(out, false)).toBe('')
    expect(line(plain, true)).toBe('Uncategorized · Bank')
    expect(line(plain, false)).toBe('Uncategorized')
  })
})
