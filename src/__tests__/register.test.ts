import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import TransactionsPage from '@/pages/transactions/TransactionsPage.vue'
import { buildRoutes } from '@/router/routes'
import AmountPad from '@/components/ledger/AmountPad.vue'
import TransactionEditor from '@/components/ledger/TransactionEditor.vue'
import {
  addDays,
  groupByDay,
  minorToPad,
  padPress,
  padToMinor,
  parseAmountInput,
  periodOf,
  shiftPeriod,
  weekStart,
  type PadKey,
} from '@/lib/register'
import type { Transaction } from '@/services/ledger'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { formatMoney, useLedgerStore } from '@/stores/ledger'
import { chooseOption, selectField } from './selectHelpers'

describe('register periods', () => {
  it('finds weeks (Monday first) and months, across year ends and leap days', () => {
    expect(weekStart('2026-12-17')).toBe('2026-12-14') // Thursday → Monday
    expect(weekStart('2026-12-14')).toBe('2026-12-14')
    expect(weekStart('2026-12-20')).toBe('2026-12-14') // Sunday ends the week
    expect(periodOf('week', '2027-01-01')).toEqual({ from: '2026-12-28', to: '2027-01-03' })
    expect(periodOf('month', '2028-02-10')).toEqual({ from: '2028-02-01', to: '2028-02-29' })
    expect(periodOf('day', '2026-03-01')).toEqual({ from: '2026-03-01', to: '2026-03-01' })
    expect(addDays('2026-03-01', -1)).toBe('2026-02-28')
  })

  it('steps periods and keeps a valid day when months differ in length', () => {
    expect(shiftPeriod('month', '2026-01-31', 1)).toBe('2026-02-28')
    expect(shiftPeriod('month', '2026-03-31', -1)).toBe('2026-02-28')
    expect(shiftPeriod('month', '2026-12-15', 1)).toBe('2027-01-15')
    expect(shiftPeriod('week', '2026-12-17', -1)).toBe('2026-12-10')
    expect(shiftPeriod('day', '2026-12-31', 1)).toBe('2027-01-01')
  })

  it('puts a heading before each new day', () => {
    const tx = (id: string, date: string) => ({ id, date }) as Transaction
    const items = groupByDay([tx('c', '2026-12-17'), tx('b', '2026-12-17'), tx('a', '2026-12-15')])
    expect(items.map((i) => (i.kind === 'day' ? `${i.date}:${i.count}` : i.tx.id))).toEqual(['2026-12-17:2', 'c', 'b', '2026-12-15:1', 'a'])
  })
})

describe('amount pad', () => {
  const type = (keys: PadKey[], decimals = 2) => keys.reduce((entry, k) => padPress(entry, k, decimals), '')

  it('builds amounts digit by digit with the currency’s decimals', () => {
    expect(type(['1', '2', '.', '5'])).toBe('12.5')
    expect(padToMinor('12.5', 2)).toBe(1250)
    expect(type(['0', '0', '7'])).toBe('7')
    expect(type(['.', '0', '5'])).toBe('0.05')
    expect(type(['1', '.', '2', '3', '4'])).toBe('1.23') // no third decimal
    expect(type(['1', '.', '2', '3', '4'], 3)).toBe('1.234')
    expect(type(['5', '.', '0'], 0)).toBe('50') // yen: no decimal point
    expect(type(['9', '9', 'back'])).toBe('9')
    expect(type(['9', 'clear'])).toBe('')
    expect(padToMinor('', 2)).toBe(0)
    expect(padToMinor('3.', 2)).toBe(300)
    expect(type(Array(20).fill('9'))).toHaveLength(13)
  })

  it('shows stored amounts for editing', () => {
    expect(minorToPad(123450, 2)).toBe('1234.5')
    expect(minorToPad(-7, 2)).toBe('0.07')
    expect(minorToPad(1500, 0)).toBe('1500')
    expect(minorToPad(0, 2)).toBe('')
  })

  it('reads typed amounts with any grouping style', () => {
    expect(parseAmountInput('1,234.50', 2)).toBe(123450)
    expect(parseAmountInput('1.234,50', 2)).toBe(123450)
    expect(parseAmountInput('1 234,5', 2)).toBe(123450)
    expect(parseAmountInput("1'234.50", 2)).toBe(123450)
    expect(parseAmountInput('1,23,456.78', 2)).toBe(12345678)
    expect(parseAmountInput('-12,5', 2)).toBe(-1250)
    expect(parseAmountInput('1,500', 0)).toBe(1500)
    expect(parseAmountInput('1,500', 2)).toBe(150000) // three digits after the comma: grouping
    expect(parseAmountInput('2.345', 3)).toBe(2345)
    for (const bad of ['', 'abc', '1e5', '--1']) expect(() => parseAmountInput(bad, 2)).toThrow()
  })
})

describe('preview ledger: Phase 5 operations', () => {
  beforeEach(() => __resetPreviewLedger())

  async function setup() {
    const cash = await ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingBalance: 100000, openingDate: '2026-01-01' })
    const bank = await ledger.accountCreate({ name: 'Bank', type: 'checking', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const tree = await ledger.categoryTree()
    const [groceries, dining] = tree.find((g) => g.name === 'Food')!.categories
    const rent = tree.find((g) => g.name === 'Housing')!.categories[0]!
    return { cash, bank, groceries: groceries!, dining: dining!, rent }
  }

  it('pages with a keyset cursor and totals per currency', async () => {
    const { cash, bank } = await setup()
    for (let i = 1; i <= 7; i++) await ledger.transactionCreate({ accountId: cash.id, date: `2026-03-0${i}`, amount: -100 * i })
    await ledger.transactionCreate({ accountId: cash.id, date: '2026-03-05', amount: 5000 })
    await ledger.transferCreate({ fromAccountId: cash.id, toAccountId: bank.id, date: '2026-03-06', amount: 2500 })
    const seen: string[] = []
    let page = await ledger.transactionList({ limit: 3 })
    while (page.length) {
      seen.push(...page.map((t) => t.id))
      const last = page[page.length - 1]!
      page = await ledger.transactionList({ limit: 3, before: { date: last.date, id: last.id } })
    }
    expect(seen).toHaveLength(10)
    expect(new Set(seen).size).toBe(10)
    const [inr] = await ledger.transactionSummary({ accountId: cash.id })
    expect(inr).toEqual({ currency: 'INR', count: 9, income: 5000, expense: -2800, transfers: -2500 })
  })

  it('bulk edits respect splits and transfers, and bulk delete takes transfers whole', async () => {
    const { cash, bank, groceries, dining, rent } = await setup()
    const plain = await ledger.transactionCreate({ accountId: cash.id, date: '2026-03-01', amount: -500 })
    const split = await ledger.transactionCreate({
      accountId: cash.id,
      date: '2026-03-02',
      amount: -900,
      splits: [
        { amount: -400, categoryId: groceries.id },
        { amount: -500, categoryId: dining.id },
      ],
    })
    const [out] = await ledger.transferCreate({ fromAccountId: cash.id, toAccountId: bank.id, date: '2026-03-03', amount: 100 })
    const result = await ledger.transactionBulkUpdate({ ids: [plain.id, split.id, out.id], categoryId: rent.id, cleared: 'cleared' })
    expect(result).toEqual({ changed: 3, skipped: 0 })
    expect((await ledger.transactionGet(plain.id)).categoryId).toBe(rent.id)
    expect((await ledger.transactionGet(split.id)).categoryId).toBeNull()
    const sides = (await ledger.transactionList()).filter((t) => t.transferId)
    expect(sides.map((t) => t.cleared)).toEqual(['cleared', 'cleared'])
    const onlyCategory = await ledger.transactionBulkUpdate({ ids: [split.id], categoryId: rent.id })
    expect(onlyCategory).toEqual({ changed: 0, skipped: 1 })

    const deleted = await ledger.transactionBulkDelete([out.id, 'missing'])
    expect(deleted).toEqual({ changed: 1, skipped: 1 })
    expect((await ledger.transactionList()).some((t) => t.transferId)).toBe(false)
  })

  it('reconciles only when the cleared balance matches the statement', async () => {
    const { cash } = await setup()
    await ledger.transactionCreate({ accountId: cash.id, date: '2026-03-01', amount: -2500, cleared: 'cleared' })
    await ledger.transactionCreate({ accountId: cash.id, date: '2026-03-02', amount: -1000 })
    await expect(ledger.accountReconcile({ accountId: cash.id, statementDate: '2026-03-31', statementBalance: 96500 })).rejects.toThrow(/difference -10.00/)
    const done = await ledger.accountReconcile({ accountId: cash.id, statementDate: '2026-03-31', statementBalance: 97500 })
    expect(done).toEqual({ reconciled: 1, clearedBalance: 97500 })
    const states = (await ledger.transactionList()).map((t) => t.cleared).sort()
    expect(states).toEqual(['reconciled', 'uncleared'])
  })

  it('merges payees and suggests the usual category', async () => {
    const { cash, groceries, dining } = await setup()
    const big = await ledger.payeeCreate({ name: 'Big Basket' })
    const bb = await ledger.payeeCreate({ name: 'BB Now', defaultCategoryId: null })
    for (const [payeeId, categoryId] of [
      [big.id, groceries.id],
      [bb.id, groceries.id],
      [bb.id, dining.id],
    ])
      await ledger.transactionCreate({ accountId: cash.id, date: '2026-03-01', amount: -100, payeeId, categoryId })
    expect(await ledger.payeeUsualCategory(bb.id)).not.toBeNull()
    const merged = await ledger.payeeMerge({ targetId: big.id, sourceIds: [bb.id] })
    expect(merged.name).toBe('Big Basket')
    expect((await ledger.payeeList()).map((p) => p.name)).toEqual(['Big Basket'])
    expect((await ledger.transactionList()).every((t) => t.payeeId === big.id)).toBe(true)
    expect(await ledger.payeeUsualCategory(big.id)).toBe(groceries.id)
    await expect(ledger.payeeMerge({ targetId: big.id, sourceIds: [big.id] })).rejects.toThrow(/itself/)
  })
})

describe('ledger components', () => {
  beforeEach(() => {
    __resetPreviewLedger()
    setActivePinia(createPinia())
  })
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('formats money from minor units without floats', () => {
    expect(formatMoney(123456789, 'INR', 2)).toMatch(/12,34,567\.89|1,234,567\.89/)
    expect(formatMoney(-1500, 'JPY', 0)).toMatch(/1,500/)
    expect(formatMoney(1234, 'KWD', 3)).toMatch(/1\.234/)
  })

  it('the amount pad types an amount from its keys', async () => {
    const pad = mount(AmountPad, { props: { modelValue: '', decimals: 2, currency: 'INR', sign: 'out', 'onUpdate:modelValue': (v: string) => pad.setProps({ modelValue: v }) } })
    for (const key of ['4', '2', 'Decimal point', '5']) {
      await pad.findAll('button').find((b) => b.attributes('aria-label') === key)!.trigger('click')
    }
    expect(pad.props('modelValue')).toBe('42.5')
    expect(pad.get('[data-testid="pad-display"]').text()).toMatch(/42\.50/)
    await pad.get('[aria-label="Delete last digit"]').trigger('click')
    expect(pad.props('modelValue')).toBe('42.')
  })

  it('quick-add saves an expense with the payee’s usual category', async () => {
    const cash = await ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const groceries = (await ledger.categoryTree()).find((g) => g.name === 'Food')!.categories[0]!
    await ledger.payeeCreate({ name: 'Corner Shop', defaultCategoryId: groceries.id })
    await useLedgerStore().load(true)

    const editor = mount(TransactionEditor, { props: { open: true, quick: true, defaultAccountId: cash.id }, attachTo: document.body })
    await flushPromises()
    const key = (label: string) => [...document.body.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === label)!
    for (const k of ['2', '5', '0']) {
      key(k).click()
      await nextTick()
    }
    const payee = document.getElementById('tx-payee') as HTMLInputElement
    payee.value = 'corner shop'
    payee.dispatchEvent(new Event('input'))
    await flushPromises()
    expect(document.getElementById('tx-category')!.textContent).toContain(groceries.name)
    document.getElementById('transaction-form')!.dispatchEvent(new Event('submit'))
    await flushPromises()

    const [saved] = await ledger.transactionList()
    expect(saved).toMatchObject({ accountId: cash.id, amount: -25000, categoryId: groceries.id })
    expect(editor.emitted('saved')).toHaveLength(1)
    editor.unmount()
  })

  it('starts a new transaction as cleared, and keeps the status of one being edited', async () => {
    const cash = await ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    await useLedgerStore().load(true)
    const submit = async () => {
      document.getElementById('transaction-form')!.dispatchEvent(new Event('submit'))
      await flushPromises()
    }
    const add = async (amount: string, choose?: string) => {
      const editor = mount(TransactionEditor, { props: { open: true, defaultAccountId: cash.id }, attachTo: document.body })
      await flushPromises()
      expect(selectField('tx-cleared')?.textContent?.trim()).toBe('Cleared')
      const field = document.getElementById('tx-amount') as HTMLInputElement
      field.value = amount
      field.dispatchEvent(new Event('input'))
      if (choose) await chooseOption('tx-cleared', choose)
      await nextTick()
      await submit()
      editor.unmount()
      return (await ledger.transactionList()).find((t) => t.amount === -Number(amount) * 100)!
    }
    expect((await add('10')).cleared).toBe('cleared')
    const pending = await add('20', 'Not cleared')
    expect(pending.cleared).toBe('uncleared')

    const editor = mount(TransactionEditor, { props: { open: true, transaction: pending }, attachTo: document.body })
    await flushPromises()
    expect(selectField('tx-cleared')?.textContent?.trim()).toBe('Not cleared')
    await submit()
    expect((await ledger.transactionList()).find((t) => t.id === pending.id)!.cleared).toBe('uncleared')
    editor.unmount()
  })

  it('keeps every side panel clear of the status and gesture bars', () => {
    const files = import.meta.glob<string>(['../components/**/*.vue', '../pages/**/*.vue', '!../components/ui/**'], { query: '?raw', import: 'default', eager: true })
    const panels = Object.entries(files).flatMap(([file, text]) => (text.match(/<SheetContent\b[^>]*>/g) ?? []).map((tag) => ({ file, tag })))
    expect(panels.length).toBeGreaterThanOrEqual(3)
    for (const { file, tag } of panels) {
      expect(tag, file).toMatch(/\bpt-safe\b/)
      expect(tag, file).toMatch(/\bpb-safe\b/)
    }
  })

  it('refuses a split whose parts do not add up', async () => {
    const cash = await ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    await useLedgerStore().load(true)
    const editor = mount(TransactionEditor, { props: { open: true, defaultAccountId: cash.id }, attachTo: document.body })
    await flushPromises()
    const set = async (el: HTMLInputElement, value: string) => {
      el.value = value
      el.dispatchEvent(new Event('input'))
      await nextTick()
    }
    await set(document.getElementById('tx-amount') as HTMLInputElement, '100')
    ;[...document.body.querySelectorAll('button')].find((b) => b.textContent?.includes('Split across categories'))!.click()
    await nextTick()
    await set(document.body.querySelector('[aria-label="Part 1 amount"]') as HTMLInputElement, '60')
    await set(document.body.querySelector('[aria-label="Part 2 amount"]') as HTMLInputElement, '30')
    expect(document.body.textContent).toMatch(/Left to assign/)
    document.getElementById('transaction-form')!.dispatchEvent(new Event('submit'))
    await flushPromises()
    expect(document.body.querySelector('[role="alert"]')?.textContent).toMatch(/add up/)
    expect(await ledger.transactionList()).toHaveLength(0)
    await set(document.body.querySelector('[aria-label="Part 2 amount"]') as HTMLInputElement, '40')
    document.getElementById('transaction-form')!.dispatchEvent(new Event('submit'))
    await flushPromises()
    const [saved] = await ledger.transactionList()
    expect(saved!.splits.map((s) => s.amount)).toEqual([-6000, -4000])
    editor.unmount()
  })
})

describe('transaction register virtual list', () => {
  const descriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight')!
  beforeEach(() => {
    __resetPreviewLedger()
    setActivePinia(createPinia())
  })
  afterEach(() => {
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', descriptor)
    document.body.innerHTML = ''
  })

  it('never measures a row while the list is hidden, so it opens on the newest rows', async () => {
    const cash = await ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    for (let i = 0; i < 40; i++) {
      await ledger.transactionCreate({ accountId: cash.id, date: addDays('2026-12-20', -i), amount: -(1000 + i) })
    }
    // happy-dom has no layout: give rows a height, and record any read taken while the list
    // is still display:none (the virtualizer would cache that row as 0 px and skip past it).
    const hiddenReads: number[] = []
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
      configurable: true,
      get(this: HTMLElement) {
        const index = this.getAttribute('data-index')
        if (index === null) return 0
        const list = this.closest<HTMLElement>('[role=list]')
        if (!list || list.style.display === 'none') {
          hiddenReads.push(Number(index))
          return 0
        }
        return this.querySelector('h3') ? 40 : 76
      },
    })
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    await router.push('/transactions')
    const main = document.createElement('div')
    main.id = 'main-content'
    // The virtualizer sizes its scroll element with clientHeight: a phone-sized viewport.
    Object.defineProperty(main, 'clientHeight', { configurable: true, value: 800 })
    document.body.appendChild(main)
    const page = mount(TransactionsPage, { global: { plugins: [router] }, attachTo: main })
    await flushPromises()
    await nextTick()

    const rows = [...main.querySelectorAll<HTMLElement>('[data-index]')]
    expect(rows.length).toBeGreaterThan(0)
    expect(hiddenReads).toEqual([])
    expect(rows[0]!.getAttribute('data-index')).toBe('0')
    page.unmount()
  })
})
