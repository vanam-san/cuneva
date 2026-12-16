import { readFileSync } from 'node:fs'
import { beforeEach, describe, expect, it } from 'vitest'
import { convertMinor, formatMinor, normalizeRate, parseMinor } from '@/lib/money'
import { ledgerBackend, PREVIEW_STORAGE_KEY } from '@/services/ledger'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'
import { tauriLedger } from '@/services/ledger/tauri'

describe('money helpers (match src-tauri/src/money.rs)', () => {
  it('parses decimals per currency without floats', () => {
    expect(parseMinor('1234.5', 2)).toBe(123450)
    expect(parseMinor('-0.07', 2)).toBe(-7)
    expect(parseMinor('.5', 2)).toBe(50)
    expect(parseMinor('1500', 0)).toBe(1500)
    expect(parseMinor('1.234', 3)).toBe(1234)
    expect(parseMinor('0.1', 2) + parseMinor('0.2', 2)).toBe(parseMinor('0.3', 2))
    for (const bad of ['', '-', '.', '1,000', '1e3', 'abc', '1.2.3']) expect(() => parseMinor(bad, 2)).toThrow()
    expect(() => parseMinor('1.005', 2)).toThrow(/decimal/)
    expect(() => parseMinor('1.5', 0)).toThrow()
    expect(() => parseMinor('99999999999999999', 2)).toThrow(/range/)
  })

  it('formats minor units', () => {
    expect(formatMinor(123450, 2)).toBe('1234.50')
    expect(formatMinor(-7, 2)).toBe('-0.07')
    expect(formatMinor(1500, 0)).toBe('1500')
    expect(formatMinor(1234, 3)).toBe('1.234')
    expect(formatMinor(0, 2)).toBe('0.00')
    expect(() => formatMinor(1.5, 2)).toThrow()
  })

  it('normalizes rates like the backend', () => {
    expect(normalizeRate('83.20')).toBe('83.2')
    expect(normalizeRate('083.2000')).toBe('83.2')
    expect(normalizeRate('.5')).toBe('0.5')
    expect(normalizeRate('100.')).toBe('100')
    for (const bad of ['', '0', '-1', '1e2', '1.0000000000001', '1234567890123456789']) expect(() => normalizeRate(bad)).toThrow()
  })

  it('converts with half-even rounding across decimal places', () => {
    expect(convertMinor(5000, 2, 2, '83.20')).toBe(416000) // $50 → ₹4,160.00
    expect(convertMinor(1000, 0, 2, '0.5612')).toBe(56120) // ¥1,000 → ₹561.20
    expect(convertMinor(10000, 2, 0, '1.7819')).toBe(178) // ₹100 → ¥178
    expect(convertMinor(1250, 3, 2, '270.15')).toBe(33769) // KD 1.250 → ₹337.69
    expect(convertMinor(100, 2, 2, '0.125')).toBe(12)
    expect(convertMinor(100, 2, 2, '0.135')).toBe(14)
    expect(convertMinor(-100, 2, 2, '0.125')).toBe(-12)
    expect(() => convertMinor(Number.MAX_SAFE_INTEGER, 2, 2, '2')).toThrow()
  })
})

describe('ledger backend selection', () => {
  it('uses preview data in a plain browser', () => {
    expect(ledgerBackend().kind).toBe('preview')
    expect(tauriLedger.kind).toBe('tauri')
  })

  it('wraps exactly the commands the Rust side registers', () => {
    const build = readFileSync('src-tauri/build.rs', 'utf8')
    const registered = new Set([...build.matchAll(/^\s+"([a-z_]+)",$/gm)].map((m) => m[1]!))
    const source = readFileSync('src/services/ledger/tauri.ts', 'utf8')
    const invoked = [...source.matchAll(/invoke\('([a-z_]+)'/g)].map((m) => m[1]!)
    expect(invoked.length).toBe(Object.keys(tauriLedger).length - 1)
    for (const command of invoked) expect(registered, command).toContain(command)
  })
})

describe('preview ledger (localStorage)', () => {
  beforeEach(() => __resetPreviewLedger())

  const cash = () => ledger.accountCreate({ name: 'Cash', type: 'cash', currency: 'INR', onBudget: true, openingBalance: 100000, openingDate: '2026-01-01' })

  it('seeds INR as the base currency and the default categories', async () => {
    const currencies = await ledger.currencyList()
    expect(currencies[0]).toMatchObject({ code: 'INR', isBase: true, enabled: true })
    const tree = await ledger.categoryTree()
    expect(tree[0]!.name).toBe('Income')
    expect(tree.length).toBe(11)
    expect(localStorage.getItem(PREVIEW_STORAGE_KEY)).toContain('"INR"')
  })

  it('keeps splits and transfers balanced and computes balances', async () => {
    const a = await cash()
    await ledger.currencySetEnabled('USD', true)
    const usd = await ledger.accountCreate({ name: 'USD wallet', type: 'cash', currency: 'USD', onBudget: false, openingDate: '2026-01-01' })
    const [rent, upkeep] = (await ledger.categoryTree())[1]!.categories

    const split = await ledger.transactionCreate({
      accountId: a.id,
      date: '2026-03-01',
      amount: -3000,
      splits: [
        { amount: -2000, categoryId: rent!.id },
        { amount: -1000, categoryId: upkeep!.id },
      ],
    })
    expect(split.splits).toHaveLength(2)
    await expect(ledger.transactionCreate({ accountId: a.id, date: '2026-03-01', amount: -3000, splits: [{ amount: -2000 }, { amount: -999 }] })).rejects.toThrow(/add up/)

    const [from, to] = await ledger.transferCreate({ fromAccountId: usd.id, toAccountId: a.id, date: '2026-03-02', amount: 5000, rate: '83.20' })
    expect([from.amount, to.amount]).toEqual([-5000, 416000])
    await expect(ledger.transferCreate({ fromAccountId: usd.id, toAccountId: a.id, date: '2026-03-02', amount: 5000 })).rejects.toThrow(/rate/)

    const balances = await ledger.balanceAccounts()
    expect(balances.find((b) => b.accountId === a.id)!.balance).toBe(100000 - 3000 + 416000)
    expect(balances.find((b) => b.accountId === usd.id)!.balance).toBe(-5000)

    await ledger.transactionDelete(to.id)
    expect(await ledger.transactionList()).toHaveLength(1)
    await expect(ledger.accountDelete(a.id)).rejects.toThrow(/archive/)
  })

  it('rejects bad input and leaves nothing half-written', async () => {
    const a = await cash()
    await expect(cash()).rejects.toThrow(/already exists/)
    await expect(ledger.transactionCreate({ accountId: a.id, date: '2026-02-30', amount: -1 })).rejects.toThrow(/date/)
    await expect(ledger.transactionCreate({ accountId: a.id, date: '2026-02-28', amount: 1.5 })).rejects.toThrow(/minor units/)
    await expect(ledger.accountCreate({ name: 'Euro', type: 'cash', currency: 'EUR', onBudget: true, openingDate: '2026-01-01' })).rejects.toThrow(/switch on EUR/)
    await expect(ledger.currencySetEnabled('INR', false)).rejects.toThrow(/base/)
    expect(await ledger.transactionList()).toEqual([])
  })

  it('filters transactions and stores budgets, rules and schedules', async () => {
    const a = await cash()
    const food = (await ledger.categoryTree())[2]!.categories[0]!
    const payee = await ledger.payeeCreate({ name: 'DMart', defaultCategoryId: food.id })
    await ledger.transactionCreate({ accountId: a.id, date: '2026-03-01', amount: -500, payeeId: payee.id, categoryId: food.id, notes: 'weekly' })
    await ledger.transactionCreate({ accountId: a.id, date: '2026-04-01', amount: 9000 })
    expect(await ledger.transactionList({ search: 'dmart' })).toHaveLength(1)
    expect(await ledger.transactionList({ fromDate: '2026-04-01' })).toHaveLength(1)
    expect(await ledger.transactionList({ categoryId: food.id })).toHaveLength(1)

    await ledger.budgetSet({ month: '2026-03', categoryId: food.id, assigned: 800000, rollover: true })
    await ledger.budgetSet({ month: '2026-03', categoryId: food.id, assigned: 900000, rollover: false })
    expect(await ledger.budgetMonth('2026-03')).toEqual([{ month: '2026-03', categoryId: food.id, assigned: 900000, rollover: false }])

    const r1 = await ledger.ruleCreate({ name: 'DMart', conditions: [{ field: 'payee', op: 'contains', value: 'dmart' }], actions: [{ action: 'setCategory', categoryId: food.id }] })
    const r2 = await ledger.ruleCreate({ name: 'Big', conditions: [{ field: 'amount', op: 'lt', value: -100000 }], actions: [{ action: 'setPayee', payeeId: payee.id }] })
    expect((await ledger.ruleReorder([r2.id, r1.id])).map((r) => r.name)).toEqual(['Big', 'DMart'])

    const s = await ledger.scheduleCreate({ name: 'Rent', accountId: a.id, amount: -2500000, frequency: { unit: 'month', interval: 1, monthDay: -1 }, startDate: '2026-01-31' })
    expect(s.nextDate).toBe('2026-01-31')
  })
})
