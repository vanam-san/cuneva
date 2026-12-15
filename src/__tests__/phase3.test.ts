import { readFileSync } from 'node:fs'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { SETTINGS_STORAGE_KEY } from '@/config/settings'
import { demoStorageKey, registerDemoReset } from '@/lib/demoData'
import { dataUrlToBytes } from '@/lib/export'
import { isSupported, unsupportedReason } from '@/services/native'
import { __resetStorageForTests, appStorage, flushStorage, initStorage, resetDemoData, storageBackend, storageStatus } from '@/services/storage'

type Call = { cmd: string; args: Record<string, unknown> }

/** Fake SQLite key/value backend behind mocked Tauri IPC. */
function mockBackend(initial: { settings?: Record<string, string>; demo?: Record<string, string> } = {}) {
  const tables = { settings: new Map(Object.entries(initial.settings ?? {})), demo: new Map(Object.entries(initial.demo ?? {})) }
  const calls: Call[] = []
  mockIPC((cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>
    calls.push({ cmd, args })
    const ns = args.ns as 'settings' | 'demo'
    switch (cmd) {
      case 'kv_load':
        return [...tables[ns]].map(([key, value]) => ({ key, value }))
      case 'kv_set':
        tables[ns].set(args.key as string, args.value as string)
        return null
      case 'kv_remove':
        tables[ns].delete(args.key as string)
        return null
      case 'db_reset_demo':
        tables.demo.clear()
        return null
      case 'activity_add':
        return { id: 1, kind: args.kind, message: args.message, createdAt: '' }
      default:
        throw new Error(`unexpected command ${cmd}`)
    }
  })
  return { tables, calls }
}

beforeEach(() => {
  localStorage.clear()
  __resetStorageForTests()
})
afterEach(() => {
  clearMocks()
  // clearMocks() leaves the object in place, which would still look like Tauri.
  const w = window as { __TAURI_INTERNALS__?: unknown; __TAURI_OS_PLUGIN_INTERNALS__?: unknown }
  delete w.__TAURI_INTERNALS__
  delete w.__TAURI_OS_PLUGIN_INTERNALS__
})

describe('storage adapter', () => {
  it('uses localStorage in the browser', async () => {
    expect(await initStorage()).toBe('localStorage')
    appStorage.setItem('k', 'v')
    expect(localStorage.getItem('k')).toBe('v')
    expect(appStorage.getItem('k')).toBe('v')
  })

  it('hydrates from SQLite and writes changes back in order, coalesced per key', async () => {
    const { tables, calls } = mockBackend({ settings: { [SETTINGS_STORAGE_KEY]: '{"a":1}', 'uitemplate:meta:sqlite-import-v1': 'x' }, demo: { [demoStorageKey('kanban')]: 'old' } })
    expect(await initStorage()).toBe('sqlite')
    expect(storageBackend()).toBe('sqlite')
    expect(appStorage.getItem(SETTINGS_STORAGE_KEY)).toBe('{"a":1}')
    expect(appStorage.getItem(demoStorageKey('kanban'))).toBe('old')

    calls.length = 0
    appStorage.setItem(demoStorageKey('kanban'), 'v1')
    appStorage.setItem(demoStorageKey('kanban'), 'v2')
    appStorage.setItem(SETTINGS_STORAGE_KEY, '{"a":2}')
    appStorage.removeItem(demoStorageKey('missing'))
    expect(appStorage.getItem(demoStorageKey('kanban'))).toBe('v2') // synchronous read of the new value
    await flushStorage()

    expect(calls.map((c) => [c.cmd, c.args.ns, c.args.key])).toEqual([
      ['kv_set', 'demo', demoStorageKey('kanban')],
      ['kv_set', 'settings', SETTINGS_STORAGE_KEY],
    ])
    expect(tables.demo.get(demoStorageKey('kanban'))).toBe('v2')
    expect(localStorage.getItem(demoStorageKey('kanban'))).toBeNull()
  })

  it('imports earlier localStorage data once, without overwriting SQLite', async () => {
    localStorage.setItem(demoStorageKey('chat'), 'from-local')
    localStorage.setItem(demoStorageKey('kanban'), 'stale-local')
    localStorage.setItem('uitemplate:appearance', '{}') // not migrated: read before first paint
    const { tables } = mockBackend({ demo: { [demoStorageKey('kanban')]: 'from-sqlite' } })
    await initStorage()
    expect(storageStatus.value.imported).toBe(1)
    expect(tables.demo.get(demoStorageKey('chat'))).toBe('from-local')
    expect(tables.demo.get(demoStorageKey('kanban'))).toBe('from-sqlite')
    expect(tables.demo.has('uitemplate:appearance')).toBe(false)
    expect(tables.settings.has('uitemplate:meta:sqlite-import-v1')).toBe(true)

    // A second launch does not import again.
    __resetStorageForTests()
    localStorage.setItem(demoStorageKey('calendar'), 'later')
    await initStorage()
    expect(storageStatus.value.imported).toBe(0)
    expect(tables.demo.has(demoStorageKey('calendar'))).toBe(false)
  })

  it('falls back to localStorage when SQLite cannot be read', async () => {
    mockIPC(() => {
      throw new Error('disk I/O error')
    })
    expect(await initStorage()).toBe('localStorage')
    expect(storageStatus.value.error).toContain('disk I/O error')
  })

  it('resets demo data in SQLite and keeps settings', async () => {
    const { tables, calls } = mockBackend({ settings: { [SETTINGS_STORAGE_KEY]: 's', 'uitemplate:meta:sqlite-import-v1': 'x' }, demo: { [demoStorageKey('a')]: '1', [demoStorageKey('b')]: '2' } })
    await initStorage()
    let resetCalled = false
    registerDemoReset('phase3-test', () => (resetCalled = true))
    expect(await resetDemoData()).toBe(2)
    expect(resetCalled).toBe(true)
    expect(calls.some((c) => c.cmd === 'db_reset_demo')).toBe(true)
    expect(tables.demo.size).toBe(0)
    expect(tables.settings.get(SETTINGS_STORAGE_KEY)).toBe('s')
    expect(appStorage.getItem(demoStorageKey('a'))).toBeNull()
  })
})

describe('platform gating', () => {
  it('reports native features as unavailable in the browser preview', () => {
    expect(isSupported('all')).toBe(false)
    expect(unsupportedReason('all')).toMatch(/Tauri app/)
  })

  it('allows desktop-only features on desktop and blocks them on Android', () => {
    mockIPC(() => null)
    const w = window as { __TAURI_OS_PLUGIN_INTERNALS__?: Record<string, string> }
    w.__TAURI_OS_PLUGIN_INTERNALS__ = { platform: 'linux', os_type: 'linux', family: 'unix', version: '6', arch: 'x86_64', eol: '\n', exe_extension: '' }
    expect(isSupported('desktop')).toBe(true)
    w.__TAURI_OS_PLUGIN_INTERNALS__ = { ...w.__TAURI_OS_PLUGIN_INTERNALS__, platform: 'android' }
    expect(isSupported('all')).toBe(true)
    expect(isSupported('desktop')).toBe(false)
    expect(unsupportedReason('desktop')).toMatch(/desktop only/)
  })
})

describe('export helpers', () => {
  it('decodes base64 and percent-encoded data URLs', () => {
    expect([...dataUrlToBytes('data:text/plain;base64,aGk=')]).toEqual([104, 105])
    expect(new TextDecoder().decode(dataUrlToBytes('data:image/svg+xml;charset=utf-8,%3Csvg%2F%3E'))).toBe('<svg/>')
    expect(() => dataUrlToBytes('nope')).toThrow()
  })
})

describe('capabilities (least privilege)', () => {
  // Vitest runs from the project root.
  const read = (p: string) => readFileSync(`src-tauri/${p}`, 'utf8')
  const perms = (file: string) =>
    (JSON.parse(read(`capabilities/${file}`)).permissions as (string | { identifier: string })[]).map((p) => (typeof p === 'string' ? p : p.identifier))
  const desktop = JSON.parse(read('capabilities/desktop.json'))
  const shared = perms('default.json')
  const desktopOnly = perms('desktop.json')
  const commands = [...read('build.rs').matchAll(/^\s+"([a-z_]+)",$/gm)].map((m) => m[1]!)

  it('grants no plugin-wide wildcards beyond the core and log defaults', () => {
    for (const p of [...shared, ...desktopOnly]) {
      expect(p).not.toMatch(/\*/)
      if (p.endsWith(':default')) expect(['core:default', 'log:default']).toContain(p)
    }
  })

  it('keeps window, tray and global-shortcut permissions out of the shared (Android) capability', () => {
    expect(shared.filter((p) => /^(core:window:allow|global-shortcut:|allow-tray-menu-action)/.test(p))).toEqual([])
    expect(desktop.platforms).toEqual(['windows', 'macOS', 'linux'])
  })

  it('limits file access without a dialog to the app sandbox', () => {
    const scope = (JSON.parse(read('capabilities/default.json')).permissions as unknown[]).find(
      (p): p is { identifier: string; allow: { path: string }[] } => typeof p === 'object' && (p as { identifier: string }).identifier === 'fs:scope',
    )
    expect(scope?.allow.map((a) => a.path)).toEqual(['$APPDATA/sandbox', '$APPDATA/sandbox/**'])
  })

  it('grants every registered app command exactly once and registers every granted one', () => {
    const handlers = [...read('src/lib.rs').matchAll(/commands::\w+::(\w+),/g)].map((m) => m[1]!)
    expect([...handlers].sort()).toEqual([...commands].sort())
    const granted = [...shared, ...desktopOnly].filter((p) => p.startsWith('allow-')).map((p) => p.slice(6).replace(/-/g, '_'))
    expect([...granted].sort()).toEqual([...commands].sort())
  })
})
