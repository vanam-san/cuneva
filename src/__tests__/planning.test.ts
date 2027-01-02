import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { readFileSync } from 'node:fs'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { DEFAULT_SETTINGS, sanitizeSettings } from '@/config/settings'
import { dueDate, Recurrence } from '@/lib/recurrence'
import { todayIso } from '@/lib/register'
import { amountMatches, describeRule, runRules, textMatches } from '@/lib/rules'
import { alertTime, CHANNEL_BILLS, CHANNEL_OVERDUE, HORIZON_DAYS, planAlerts } from '@/services/alerts'
import type { AmountDirection, AmountOp, Frequency, Occurrence, Rule, TextOp, WeekendShift } from '@/services/ledger'
import { __resetPreviewLedger, previewLedger as ledger } from '@/services/ledger/preview'

// Phase 6: rules, schedules and alerts. The shared cases are also run by `cargo test`, so the
// Rust engine and this TypeScript copy (used by the browser preview) give the same answers.
const cases = JSON.parse(readFileSync('src-tauri/tests/fixtures/rules-schedules-cases.json', 'utf8')) as {
  text: { op: TextOp; haystack: string; needle: string; expect: boolean }[]
  amount: { op: AmountOp; value: number; direction?: AmountDirection; amount: number; expect: boolean }[]
  recurrence: { name: string; frequency: Frequency; start: string; end?: string; expect: string[] }[]
  weekend: { shift: WeekendShift; date: string; due: string }[]
}

describe('where alerts exist', () => {
  afterEach(() => {
    clearMocks()
    vi.unstubAllEnvs()
    vi.unstubAllGlobals()
    vi.resetModules()
  })

  it.each([
    ['windows', false],
    ['linux', false],
    ['android', true],
  ])('on %s: %s', async (platform, available) => {
    vi.resetModules()
    vi.stubEnv('TAURI_ENV_PLATFORM', platform)
    const calls: string[] = []
    mockIPC((cmd) => {
      calls.push(cmd)
      return true
    })
    vi.stubGlobal('Notification', { permission: 'granted' })
    const alerts = await import('@/services/alerts')
    expect(alerts.alertsAvailable()).toBe(available)
    expect(await alerts.alertPermission()).toBe(available ? 'granted' : 'unavailable')
    if (!available) expect(calls).toEqual([])
  })
})

describe('shared rule and schedule cases (match src-tauri/src/services)', () => {
  it.each(cases.text)('text $op “$needle” in “$haystack” → $expect', (c) => {
    expect(textMatches(c.op, c.haystack, c.needle)).toBe(c.expect)
  })

  it.each(cases.amount)('amount $op $value ($direction) for $amount → $expect', (c) => {
    expect(amountMatches(c.op, c.value, c.direction, c.amount)).toBe(c.expect)
  })

  it.each(cases.recurrence)('recurrence: $name', (c) => {
    expect(new Recurrence(c.frequency, c.start, c.end ?? null).first(c.expect.length + 1).slice(0, c.expect.length)).toEqual(c.expect)
  })

  it.each(cases.weekend)('weekend $shift: $date → $due', (c) => {
    expect(dueDate(c.date, c.shift)).toBe(c.due)
  })

  it('turns "for N payments" into the date of the N-th payment', () => {
    const r = new Recurrence({ unit: 'month', interval: 1 }, '2026-01-31')
    expect(r.nthDate(3)).toBe('2026-03-31')
    expect(r.nthDate(2)).toBe('2026-02-28')
    expect(new Recurrence({ unit: 'month', interval: 1 }, '2026-01-31', '2026-02-01').nthDate(3)).toBeNull()
  })
})

describe('rules engine (TypeScript copy)', () => {
  const rule = (id: string, over: Partial<Rule>): Rule => ({
    id,
    name: id,
    enabled: true,
    sortOrder: 0,
    matchMode: 'all',
    conditions: [{ field: 'payee', op: 'contains', value: 'swiggy' }],
    actions: [],
    ...over,
  })
  const subject = { payeeTexts: ['UPI/SWIGGY/123'], notes: '', amount: -45000, accountId: 'a' }
  const empty = { payeeId: null, categoryId: null, tagIds: [] }

  it('runs payee rules first, then category rules against the cleaned payee', () => {
    const rules = [
      rule('food', { conditions: [{ field: 'payee', op: 'is', value: 'Swiggy' }], actions: [{ action: 'setCategory', categoryId: 'food' }] }),
      rule('clean', { actions: [{ action: 'setPayee', payeeId: 'p-swiggy' }] }),
    ]
    const out = runRules(rules, subject, empty, 'fillEmpty', true, (id) => (id === 'p-swiggy' ? 'Swiggy' : undefined))
    expect(out).toMatchObject({ payeeId: 'p-swiggy', categoryId: 'food' })
    expect(out.ruleIds.sort()).toEqual(['clean', 'food'])
  })

  it('lets the first rule win a field and adds up tags; fill-empty keeps what is set', () => {
    const rules = [
      rule('a', { actions: [{ action: 'setCategory', categoryId: 'one' }, { action: 'addTags', tagIds: ['t1'] }] }),
      rule('b', { actions: [{ action: 'setCategory', categoryId: 'two' }, { action: 'addTags', tagIds: ['t2'] }] }),
    ]
    const out = runRules(rules, subject, empty, 'fillEmpty', true, () => undefined)
    expect(out.categoryId).toBe('one')
    expect(out.tagIds).toEqual(['t1', 't2'])
    const kept = runRules(rules, subject, { ...empty, categoryId: 'mine' }, 'fillEmpty', true, () => undefined)
    expect(kept.categoryId).toBeNull()
    expect(runRules(rules, subject, { ...empty, categoryId: 'mine' }, 'overwrite', true, () => undefined).categoryId).toBe('one')
  })

  it('never matches a rule with no conditions, a disabled rule, or a category on a split', () => {
    const rules = [
      rule('none', { conditions: [], actions: [{ action: 'setCategory', categoryId: 'x' }] }),
      rule('off', { enabled: false, actions: [{ action: 'setCategory', categoryId: 'x' }] }),
    ]
    expect(runRules(rules, subject, empty, 'fillEmpty', true, () => undefined).categoryId).toBeNull()
    const cat = [rule('c', { actions: [{ action: 'setCategory', categoryId: 'x' }] })]
    expect(runRules(cat, subject, empty, 'fillEmpty', false, () => undefined).categoryId).toBeNull()
  })

  it('describes a rule in words', () => {
    const text = describeRule(
      {
        matchMode: 'all',
        conditions: [
          { field: 'payee', op: 'contains', value: 'swiggy' },
          { field: 'amount', op: 'gt', value: 50000, direction: 'expense' },
        ],
        actions: [{ action: 'setCategory', categoryId: 'food' }],
      },
      { payee: () => undefined, category: () => 'Food', tag: () => undefined, account: () => undefined, money: (m) => `₹${m / 100}` },
    )
    expect(text).toBe('If payee contains “swiggy” and money out is more than ₹500 → category Food')
  })
})

describe('local dates and alert times', () => {
  const zoned = (tz: string, fn: () => void) => {
    const was = process.env.TZ
    process.env.TZ = tz
    try {
      fn()
    } finally {
      process.env.TZ = was
    }
  }

  it.each([
    // 2026-12-19 20:00 UTC is already the 20th in Kolkata and Kiritimati, still the 19th in Pago Pago.
    ['Asia/Kolkata', '2026-12-20'],
    ['Pacific/Kiritimati', '2026-12-20'],
    ['Pacific/Pago_Pago', '2026-12-19'],
    ['Europe/Berlin', '2026-12-19'],
  ])('uses the phone’s own date in %s', (tz, expected) => {
    zoned(tz, () => expect(todayIso(new Date('2026-12-19T20:00:00Z'))).toBe(expected))
  })

  it('sets alerts at 09:00 local time, also across a daylight-saving change', () => {
    zoned('Europe/Berlin', () => {
      // The clocks go forward on 2026-03-29 and back on 2026-10-25.
      expect(alertTime('2026-03-28').toISOString()).toBe('2026-03-28T08:00:00.000Z')
      expect(alertTime('2026-03-29').toISOString()).toBe('2026-03-29T07:00:00.000Z')
      expect(alertTime('2026-10-25').toISOString()).toBe('2026-10-25T08:00:00.000Z')
    })
    zoned('Asia/Kolkata', () => expect(alertTime('2026-12-20').toISOString()).toBe('2026-12-20T03:30:00.000Z'))
  })
})

describe('alert planning', () => {
  const item = (over: Partial<Occurrence>): Occurrence => ({
    scheduleId: 's1',
    name: 'Rent',
    accountId: 'a',
    transferAccountId: null,
    amount: -2500000,
    payeeId: null,
    categoryId: null,
    date: '2026-12-25',
    dueDate: '2026-12-25',
    overdue: false,
    autoPost: false,
    ...over,
  })
  const today = '2026-12-19'
  const now = new Date(2026, 11, 19, 8, 0)
  const settings = DEFAULT_SETTINGS.alerts
  const describe_ = (o: Occurrence) => `${o.name} ₹${-o.amount / 100}`

  it('plans a bill-due alert N days before, an overdue alert the day after and the reminder', () => {
    const out = planAlerts([item({})], today, now, settings, describe_)
    expect(out.map((a) => [a.channelId, a.at.getDate(), a.title])).toEqual([
      [CHANNEL_BILLS, 22, 'A bill is due in 3 days'],
      [CHANNEL_OVERDUE, 26, 'A scheduled item is overdue'],
      [CHANNEL_OVERDUE, 2, `You haven't opened Cuneva for ${HORIZON_DAYS} days`],
    ])
    expect(new Set(out.map((a) => a.id)).size).toBe(out.length)
  })

  it('keeps names and amounts out of alerts unless details are on', () => {
    const [hidden] = planAlerts([item({})], today, now, settings, describe_)
    expect(hidden!.body).not.toMatch(/Rent|25000/)
    const [shown] = planAlerts([item({})], today, now, { ...settings, showDetails: true }, describe_)
    expect(shown!.body).toBe('Rent ₹25000.')
  })

  it('groups bills due the same day and skips income, auto-post overdue and past times', () => {
    const out = planAlerts(
      [
        item({}),
        item({ scheduleId: 's2', name: 'Phone' }),
        item({ scheduleId: 's3', name: 'Salary', amount: 9000000 }),
        item({ scheduleId: 's4', name: 'SIP', autoPost: true, date: '2026-12-30', dueDate: '2026-12-30' }),
        // Due in 3 days is today 09:00; at 10:00 that time has passed.
        item({ scheduleId: 's5', name: 'Gym', date: '2026-12-22', dueDate: '2026-12-22' }),
      ],
      today,
      new Date(2026, 11, 19, 10, 0),
      settings,
      describe_,
    )
    const bills = out.filter((a) => a.channelId === CHANNEL_BILLS)
    expect(bills.map((a) => [a.at.getDate(), a.title])).toEqual([
      [22, '2 bills are due in 3 days'],
      [27, 'A bill is due in 3 days'],
    ])
    const overdue = out.filter((a) => a.channelId === CHANNEL_OVERDUE && !a.title.startsWith('You'))
    expect(overdue.map((a) => a.at.getDate())).toEqual([23, 26])
  })

  it('plans nothing when both alerts are off', () => {
    expect(planAlerts([item({})], today, now, { ...settings, billDue: false, overdue: false }, describe_)).toEqual([])
  })

  it('validates stored alert settings', () => {
    expect(sanitizeSettings({ alerts: { billDue: false, billDueDays: 99, showDetails: 'yes' } }).alerts).toEqual({ ...settings, billDue: false })
    expect(sanitizeSettings({}).alerts).toEqual(settings)
  })
})

describe('preview backend: rules and schedules', () => {
  beforeEach(() => __resetPreviewLedger())

  async function setup() {
    const account = await ledger.accountCreate({ name: 'Bank', type: 'bank', currency: 'INR', onBudget: true, openingDate: '2026-01-01' })
    const food = (await ledger.categoryTree()).filter((g) => g.kind === 'expense').flatMap((g) => g.categories)[0]!
    return { account, food }
  }

  it('fills an empty category on manual entry, but keeps one that was chosen', async () => {
    const { account, food } = await setup()
    const swiggy = await ledger.payeeCreate({ name: 'Swiggy' })
    await ledger.ruleCreate({ name: 'Food', enabled: true, matchMode: 'all', conditions: [{ field: 'payee', op: 'contains', value: 'swiggy' }], actions: [{ action: 'setCategory', categoryId: food.id }] })
    const filled = await ledger.transactionCreate({ accountId: account.id, date: '2026-12-01', amount: -45000, payeeId: swiggy.id })
    expect(filled.categoryId).toBe(food.id)
    const other = (await ledger.categoryTree()).filter((g) => g.kind === 'expense').flatMap((g) => g.categories).find((c) => c.id !== food.id)!
    const kept = await ledger.transactionCreate({ accountId: account.id, date: '2026-12-02', amount: -45000, payeeId: swiggy.id, categoryId: other.id })
    expect(kept.categoryId).toBe(other.id)
  })

  it('previews and applies a rule to past transactions, fill-empty by default', async () => {
    const { account, food } = await setup()
    const swiggy = await ledger.payeeCreate({ name: 'Swiggy' })
    for (const date of ['2026-10-01', '2026-11-01', '2026-12-01']) await ledger.transactionCreate({ accountId: account.id, date, amount: -30000, payeeId: swiggy.id })
    const input = { name: 'Food', enabled: true, matchMode: 'all' as const, conditions: [{ field: 'payee' as const, op: 'contains' as const, value: 'swiggy' }], actions: [{ action: 'setCategory' as const, categoryId: food.id }] }
    const rule = await ledger.ruleCreate(input)
    const preview = await ledger.rulePreview(rule.id, input, '2026-11-01', 'fillEmpty')
    expect(preview).toMatchObject({ matched: 2, changed: 2, months: ['2026-11', '2026-12'] })
    expect((await ledger.ruleApply(rule.id, '2026-11-01', 'fillEmpty')).changed).toBe(2)
    expect((await ledger.rulePreview(rule.id, input, null, 'fillEmpty')).changed).toBe(1)
  })

  it('lists, posts and skips schedule dates, and auto-posts after unlock', async () => {
    const { account } = await setup()
    const rent = await ledger.scheduleCreate({ name: 'Rent', accountId: account.id, amount: -2500000, frequency: { unit: 'month', interval: 1 }, startDate: '2026-11-30' })
    const upcoming = await ledger.scheduleUpcoming('2026-12-19', 30)
    expect(upcoming.map((o) => [o.date, o.overdue])).toEqual([
      ['2026-11-30', true],
      ['2026-12-30', false],
    ])
    const posted = await ledger.schedulePost(rent.id, '2026-11-30', { amount: -2600000 })
    expect(posted[0]).toMatchObject({ amount: -2600000, date: '2026-11-30', cleared: 'cleared', scheduleId: rent.id })
    await expect(ledger.schedulePost(rent.id, '2026-11-30')).rejects.toThrow()
    expect((await ledger.scheduleSkip(rent.id, '2026-12-30')).nextDate).toBe('2027-01-30')

    const sip = await ledger.scheduleCreate({ name: 'SIP', accountId: account.id, amount: -500000, frequency: { unit: 'month', interval: 1, monthDay: 5 }, startDate: '2026-10-05', autoPost: true })
    const first = await ledger.scheduleAutoPost('2026-12-19')
    expect(first.posted.map((p) => p.date)).toEqual(['2026-10-05', '2026-11-05', '2026-12-05'])
    const rows = await ledger.transactionList()
    expect(first.posted.map((p) => rows.find((t) => t.id === p.transactionId)!.cleared)).toEqual(['cleared', 'cleared', 'cleared'])
    expect((await ledger.scheduleList()).find((s) => s.id === sip.id)!.nextDate).toBe('2027-01-05')
    // The clock set back: nothing is posted.
    expect(await ledger.scheduleAutoPost('2026-12-01')).toMatchObject({ clockBack: true, posted: [] })
    // After more than 45 days it asks first.
    const later = await ledger.scheduleAutoPost('2027-03-01')
    expect(later.needsConfirmation).toBe(2)
    expect((await ledger.scheduleAutoPost('2027-03-01', true)).posted).toHaveLength(2)
  })

  it('refuses a zero amount, a weekend shift on a daily schedule and a schedule with no dates', async () => {
    const { account } = await setup()
    const base = { name: 'X', accountId: account.id, amount: -100, frequency: { unit: 'month' as const, interval: 1 }, startDate: '2026-12-01' }
    await expect(ledger.scheduleCreate({ ...base, amount: 0 })).rejects.toThrow()
    await expect(ledger.scheduleCreate({ ...base, frequency: { unit: 'day', interval: 1, weekend: 'after' } })).rejects.toThrow()
    await expect(ledger.scheduleCreate({ ...base, startDate: '2026-12-31', endDate: '2026-12-01' })).rejects.toThrow()
  })
})
