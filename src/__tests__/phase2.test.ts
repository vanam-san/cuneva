import { describe, expect, it } from 'vitest'
import { NAV_SECTIONS } from '@/config/navigation'
import { DEFAULT_SETTINGS, sanitizeSettings } from '@/config/settings'
import { demoEvents, filterEvents, removeEvent, upsertEvent } from '@/data/calendar'
import { demoConversations, searchConversations } from '@/data/chat'
import { demoCustomers } from '@/data/customers'
import { dailyMetrics, inRange, presetRange, previousRange } from '@/data/dashboard'
import { ROOT_ID, childrenOf, demoFileSystem, folderSize, pathOf, removeNode, sortNodes, validateName } from '@/data/files'
import { checkoutSchema, inviteSchema, isUsernameAvailable, loginSchema, registrationSchema } from '@/data/formSchemas'
import { demoBoard, moveTask, removeTask, upsertTask } from '@/data/kanban'
import { CHART_DEMOS } from '@/data/charts'
import { DEMO_STORAGE_PREFIX, demoStorageKey, registerDemoReset, resetAllDemoData } from '@/lib/demoData'
import { csvField, toCsv } from '@/lib/export'
import { renderMarkdown } from '@/lib/markdown'
import { createRng } from '@/lib/random'
import { SECTION_PAGES } from '@/router/pages'

describe('demo data generators', () => {
  it('are deterministic for a given seed', () => {
    const a = createRng(42)
    const b = createRng(42)
    expect(Array.from({ length: 5 }, () => a.next())).toEqual(Array.from({ length: 5 }, () => b.next()))
    expect(demoCustomers()).toEqual(demoCustomers())
    const now = new Date(2026, 5, 1)
    expect(demoBoard(now)).toEqual(demoBoard(now))
    expect(demoEvents(now)).toEqual(demoEvents(now))
  })

  it('produce a dataset for every chart demo', () => {
    expect(CHART_DEMOS).toHaveLength(19)
    for (const demo of CHART_DEMOS) expect(demo.datasets.length).toBeGreaterThan(0)
  })
})

describe('CSV export', () => {
  it('escapes quotes, commas and newlines per RFC 4180', () => {
    expect(csvField('plain')).toBe('plain')
    expect(csvField('a,b')).toBe('"a,b"')
    expect(csvField('say "hi"')).toBe('"say ""hi"""')
    expect(csvField('line\nbreak')).toBe('"line\nbreak"')
    expect(csvField(null)).toBe('')
  })

  it('neutralises spreadsheet formula injection', () => {
    expect(csvField('=SUM(A1)')).toBe("'=SUM(A1)")
    expect(csvField('+1')).toBe("'+1")
    expect(csvField('@cmd')).toBe("'@cmd")
  })

  it('builds a header row and CRLF-separated rows', () => {
    const csv = toCsv([{ a: 1, b: 'x,y' }], [
      { header: 'A', value: (r) => r.a },
      { header: 'B', value: (r) => r.b },
    ])
    expect(csv).toBe('A,B\r\n1,"x,y"')
  })
})

describe('form schemas', () => {
  it('validates registration including matching passwords', () => {
    const ok = { username: 'ada_l', email: 'ada@example.com', password: 'Secret123', confirmPassword: 'Secret123', terms: true }
    expect(registrationSchema.safeParse(ok).success).toBe(true)
    const mismatch = registrationSchema.safeParse({ ...ok, confirmPassword: 'Other123' })
    expect(mismatch.success).toBe(false)
    expect(mismatch.error?.issues[0]?.path).toEqual(['confirmPassword'])
    expect(registrationSchema.safeParse({ ...ok, username: 'Ada!' }).success).toBe(false)
    expect(registrationSchema.safeParse({ ...ok, terms: false }).success).toBe(false)
  })

  it('requires an address unless pickup is chosen', () => {
    const base = { fullName: 'Ada', country: 'Germany', postalCode: '10115', gift: false }
    expect(checkoutSchema.safeParse({ ...base, delivery: 'standard' }).success).toBe(false)
    expect(checkoutSchema.safeParse({ ...base, delivery: 'standard', address: 'Main St 1' }).success).toBe(true)
    expect(checkoutSchema.safeParse({ ...base, delivery: 'pickup' }).success).toBe(false)
    expect(checkoutSchema.safeParse({ ...base, delivery: 'pickup', pickupStore: 'Airport' }).success).toBe(true)
  })

  it('rejects duplicate and empty invite lists', () => {
    const m = { email: 'a@example.com', role: 'viewer' as const }
    expect(inviteSchema.safeParse({ team: 'Core', members: [m] }).success).toBe(true)
    expect(inviteSchema.safeParse({ team: 'Core', members: [m, { ...m, email: 'A@example.com' }] }).success).toBe(false)
    expect(inviteSchema.safeParse({ team: 'Core', members: [] }).success).toBe(false)
  })

  it('validates demo login input and the simulated username check', async () => {
    expect(loginSchema.safeParse({ email: 'x@example.com', password: '12345678' }).success).toBe(true)
    expect(loginSchema.safeParse({ email: 'nope', password: '1' }).success).toBe(false)
    expect(await isUsernameAvailable('admin', 0)).toBe(false)
    expect(await isUsernameAvailable('someone_new', 0)).toBe(true)
  })
})

describe('kanban board', () => {
  const board = demoBoard(new Date(2026, 0, 1))
  const first = board[0]!.tasks[0]!

  it('moves a task between columns at an index', () => {
    const moved = moveTask(board, first.id, 'done', 0)
    expect(moved.find((c) => c.id === 'done')!.tasks[0]!.id).toBe(first.id)
    expect(moved[0]!.tasks.some((t) => t.id === first.id)).toBe(false)
    expect(moved.flatMap((c) => c.tasks)).toHaveLength(board.flatMap((c) => c.tasks).length)
  })

  it('ignores unknown tasks or columns and does not mutate the input', () => {
    const snapshot = JSON.stringify(board)
    expect(moveTask(board, 'missing', 'done')).toBe(board)
    expect(moveTask(board, first.id, 'missing')).toBe(board)
    moveTask(board, first.id, 'done')
    expect(JSON.stringify(board)).toBe(snapshot)
  })

  it('adds, updates and removes tasks', () => {
    const added = upsertTask(board, 'todo', { id: 'new', title: 'New', priority: 'low' })
    expect(added.find((c) => c.id === 'todo')!.tasks.at(-1)!.id).toBe('new')
    const updated = upsertTask(added, 'todo', { id: 'new', title: 'Renamed', priority: 'high' })
    expect(updated.flatMap((c) => c.tasks).find((t) => t.id === 'new')!.title).toBe('Renamed')
    expect(removeTask(updated, 'new').flatMap((c) => c.tasks).some((t) => t.id === 'new')).toBe(false)
  })
})

describe('calendar events', () => {
  const events = demoEvents(new Date(2026, 5, 15))

  it('upserts and removes events', () => {
    const e = { id: 'x', title: 'Launch', start: '2026-06-20', end: '2026-06-21', allDay: true, category: 'work' as const }
    const added = upsertEvent(events, e)
    expect(added).toHaveLength(events.length + 1)
    expect(upsertEvent(added, { ...e, title: 'Moved' }).find((x) => x.id === 'x')!.title).toBe('Moved')
    expect(removeEvent(added, 'x')).toHaveLength(events.length)
  })

  it('filters by category and title', () => {
    expect(filterEvents(events, [])).toHaveLength(0)
    const work = filterEvents(events, ['work'])
    expect(work.every((e) => e.category === 'work')).toBe(true)
    const q = work[0]!.title.slice(0, 4)
    expect(filterEvents(events, ['work'], q).every((e) => e.title.toLowerCase().includes(q.toLowerCase()))).toBe(true)
  })
})

describe('chat search', () => {
  it('matches names and message text', () => {
    const list = demoConversations(new Date(2026, 0, 1))
    expect(searchConversations(list, '')).toHaveLength(list.length)
    expect(searchConversations(list, list[0]!.name.split(' ')[0]!)).toContainEqual(list[0])
    expect(searchConversations(list, 'zzz-no-match')).toHaveLength(0)
  })
})

describe('demo file system', () => {
  const fs = demoFileSystem(new Date(2026, 0, 1))

  it('builds paths, sorts folders first and sums folder sizes', () => {
    const docs = childrenOf(fs, ROOT_ID).find((n) => n.name === 'Documents')!
    expect(pathOf(fs, docs.id).map((n) => n.name)).toEqual(['Home', 'Documents'])
    const sorted = sortNodes(childrenOf(fs, docs.id), 'name')
    expect(sorted[0]!.kind).toBe('folder')
    const files = childrenOf(fs, docs.id).filter((n) => n.kind === 'file')
    expect(folderSize(fs, docs.id)).toBe(files.reduce((s, n) => s + n.size, 0))
  })

  it('removes folders recursively', () => {
    const docs = childrenOf(fs, ROOT_ID).find((n) => n.name === 'Documents')!
    const after = removeNode(fs, docs.id)
    expect(after.some((n) => n.id === docs.id || n.parentId === docs.id || n.parentId === 'd-archive')).toBe(false)
  })

  it('validates names', () => {
    expect(validateName(fs, ROOT_ID, '')).toMatch(/empty/)
    expect(validateName(fs, ROOT_ID, 'a/b')).toMatch(/invalid/)
    expect(validateName(fs, ROOT_ID, 'documents')).toMatch(/exists/)
    expect(validateName(fs, ROOT_ID, 'Music')).toBeNull()
  })
})

describe('markdown rendering', () => {
  // happy-dom's DOM drops <h1> inside DOMPurify (real browsers keep it), so assert on <p>/<strong>.
  it('renders Markdown and strips scripts, raw HTML and event handlers', () => {
    const html = renderMarkdown('**Bold** text\n\n<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[x](javascript:alert(1))')
    expect(html).toContain('<strong>Bold</strong>')
    expect(html).not.toMatch(/<script/i)
    expect(html).not.toMatch(/<[^>]*\sonerror=/i)
    expect(html).toContain('&lt;script&gt;') // escaped as text, never executed
    expect(html).not.toMatch(/<img/i)
    expect(html).not.toMatch(/href="javascript:/i)
  })
})

describe('dashboard date ranges', () => {
  const today = new Date(2026, 5, 30)
  const rows = dailyMetrics(today)

  it('filters inclusive ranges and computes the previous period', () => {
    const range = presetRange(7, today)
    expect(inRange(rows, range)).toHaveLength(7)
    const prev = previousRange(range)
    expect(inRange(rows, prev)).toHaveLength(7)
    expect(prev.end.getTime()).toBeLessThan(range.start.getTime())
  })
})

describe('reset demo data', () => {
  it('clears only demo keys and runs registered resetters', () => {
    const store = new Map<string, string>()
    const storage = {
      get length() { return store.size },
      key: (i: number) => [...store.keys()][i] ?? null,
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
      removeItem: (k: string) => void store.delete(k),
      clear: () => store.clear(),
    } as Storage
    storage.setItem(demoStorageKey('kanban'), '{}')
    storage.setItem(demoStorageKey('calendar'), '{}')
    storage.setItem('uitemplate:settings', '{}')
    let called = false
    registerDemoReset('test', () => (called = true))
    expect(resetAllDemoData(storage)).toBe(2)
    expect([...store.keys()]).toEqual(['uitemplate:settings'])
    expect(called).toBe(true)
    expect(DEMO_STORAGE_PREFIX).toBe('uitemplate:demo:')
  })

  it('keeps user settings valid and separate from demo data', () => {
    expect(sanitizeSettings({ locale: 'xx', weekStartsOn: 5 })).toEqual(DEFAULT_SETTINGS)
  })
})

describe('section pages', () => {
  it('registers a real page for every section', () => {
    const pending = NAV_SECTIONS.filter((s) => !SECTION_PAGES[s.id]).map((s) => s.id)
    expect(pending).toEqual([])
    for (const s of NAV_SECTIONS) expect(s.phase).toBeLessThanOrEqual(3)
  })
})
