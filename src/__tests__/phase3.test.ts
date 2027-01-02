import { existsSync, readFileSync } from 'node:fs'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { SETTINGS_STORAGE_KEY } from '@/config/settings'
import { dataUrlToBytes } from '@/lib/export'
import { isSupported, unsupportedReason } from '@/services/native'
import { __resetStorageForTests, appStorage, flushStorage, initStorage, storageBackend, storageStatus } from '@/services/storage'

type Call = { cmd: string; args: Record<string, unknown> }

/** Fake SQLite settings table behind mocked Tauri IPC. */
function mockBackend(initial: Record<string, string> = {}) {
  const settings = new Map(Object.entries(initial))
  const calls: Call[] = []
  mockIPC((cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>
    calls.push({ cmd, args })
    if (args.ns !== 'settings') throw new Error(`unknown namespace ${String(args.ns)}`)
    switch (cmd) {
      case 'kv_load':
        return [...settings].map(([key, value]) => ({ key, value }))
      case 'kv_set':
        settings.set(args.key as string, args.value as string)
        return null
      case 'kv_remove':
        settings.delete(args.key as string)
        return null
      default:
        throw new Error(`unexpected command ${cmd}`)
    }
  })
  return { settings, calls }
}

const IMPORTED = 'cuneva:meta:sqlite-import-v1'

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
    const { settings, calls } = mockBackend({ [SETTINGS_STORAGE_KEY]: '{"a":1}', [IMPORTED]: 'x' })
    expect(await initStorage()).toBe('sqlite')
    expect(storageBackend()).toBe('sqlite')
    expect(appStorage.getItem(SETTINGS_STORAGE_KEY)).toBe('{"a":1}')

    calls.length = 0
    appStorage.setItem(SETTINGS_STORAGE_KEY, '{"a":2}')
    appStorage.setItem(SETTINGS_STORAGE_KEY, '{"a":3}')
    appStorage.setItem('cuneva:other', 'o')
    appStorage.removeItem('cuneva:missing')
    expect(appStorage.getItem(SETTINGS_STORAGE_KEY)).toBe('{"a":3}') // synchronous read of the new value
    await flushStorage()

    expect(calls.map((c) => [c.cmd, c.args.ns, c.args.key])).toEqual([
      ['kv_set', 'settings', SETTINGS_STORAGE_KEY],
      ['kv_set', 'settings', 'cuneva:other'],
    ])
    expect(settings.get(SETTINGS_STORAGE_KEY)).toBe('{"a":3}')
    expect(localStorage.getItem(SETTINGS_STORAGE_KEY)).toBeNull()
  })

  it('imports earlier localStorage settings once, without overwriting SQLite', async () => {
    localStorage.setItem(SETTINGS_STORAGE_KEY, 'from-local')
    localStorage.setItem('cuneva:appearance', '{}') // not migrated: read before first paint
    const { settings } = mockBackend()
    await initStorage()
    expect(storageStatus.value.imported).toBe(1)
    expect(settings.get(SETTINGS_STORAGE_KEY)).toBe('from-local')
    expect(settings.has('cuneva:appearance')).toBe(false)
    expect(settings.has(IMPORTED)).toBe(true)

    // A second launch does not import again.
    __resetStorageForTests()
    localStorage.setItem(SETTINGS_STORAGE_KEY, 'later')
    await initStorage()
    expect(storageStatus.value.imported).toBe(0)
    expect(settings.get(SETTINGS_STORAGE_KEY)).toBe('from-local')
  })

  it('keeps the SQLite value when both stores have settings', async () => {
    localStorage.setItem(SETTINGS_STORAGE_KEY, 'stale-local')
    const { settings } = mockBackend({ [SETTINGS_STORAGE_KEY]: 'from-sqlite' })
    await initStorage()
    expect(storageStatus.value.imported).toBe(0)
    expect(settings.get(SETTINGS_STORAGE_KEY)).toBe('from-sqlite')
  })

  it('falls back to localStorage when SQLite cannot be read', async () => {
    mockIPC(() => {
      throw new Error('disk I/O error')
    })
    expect(await initStorage()).toBe('localStorage')
    expect(storageStatus.value.error).toContain('disk I/O error')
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


describe('capabilities (least privilege, local-only)', () => {
  // Vitest runs from the project root.
  const read = (p: string) => readFileSync(`src-tauri/${p}`, 'utf8')
  const perms = (file: string) =>
    (JSON.parse(read(`capabilities/${file}`)).permissions as (string | { identifier: string })[]).map((p) => (typeof p === 'string' ? p : p.identifier))
  const shared = perms('default.json')
  const all = shared
  const commands = [...read('build.rs').matchAll(/^\s+"([a-z_]+)",$/gm)].map((m) => m[1]!)

  it('grants no plugin-wide wildcards beyond the core and log defaults', () => {
    for (const p of all) {
      expect(p).not.toMatch(/\*/)
      if (p.endsWith(':default')) expect(['core:default', 'log:default']).toContain(p)
    }
  })

  it('grants no shell, HTTP, clipboard, notification, global-shortcut or window-control permissions', () => {
    expect(all.filter((p) => /^(shell|http|clipboard-manager|notification|global-shortcut|core:window:allow):?/.test(p))).toEqual([])
  })

  it('writes files only from Rust, which keeps an older file when a save fails', () => {
    expect(all.filter((p) => p.startsWith('fs:allow-write'))).toEqual([])
  })

  it('reaches files only through dialogs: no fs scope and no directory listing', () => {
    expect(all.filter((p) => p === 'fs:scope' || p === 'fs:allow-read-dir')).toEqual([])
    expect(read('src/lib.rs')).not.toMatch(/sandbox/)
  })

  it('gives the desktop app no extra capability, tray or tray-icon feature (D31)', () => {
    expect(existsSync('src-tauri/capabilities/desktop.json')).toBe(false)
    expect(existsSync('src-tauri/src/tray.rs')).toBe(false)
    expect(shared.filter((p) => p.includes('tray'))).toEqual([])
    expect(read('Cargo.toml')).not.toContain('tray-icon')
  })

  it('grants every registered app command exactly once and registers every granted one', () => {
    const handlers = [...read('src/lib.rs').matchAll(/commands::\w+::(\w+),/g)].map((m) => m[1]!)
    expect([...handlers].sort()).toEqual([...commands].sort())
    const granted = all.filter((p) => p.startsWith('allow-')).map((p) => p.slice(6).replace(/-/g, '_'))
    expect([...granted].sort()).toEqual([...commands].sort())
  })

  it('does not register plugins that were removed with the showcase', () => {
    const lib = read('src/lib.rs')
    const cargo = read('Cargo.toml')
    for (const name of ['clipboard_manager', 'global_shortcut']) expect(lib).not.toContain(`tauri_plugin_${name}`)
    for (const name of ['clipboard-manager', 'global-shortcut']) expect(cargo).not.toContain(`tauri-plugin-${name}`)
  })
})

describe('content security policy (local-only)', () => {
  const csp = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).app.security.csp as Record<string, string>

  it('allows no remote origin in any directive', () => {
    for (const [directive, value] of Object.entries(csp)) {
      expect(value, directive).not.toMatch(/https?:\/\/(?!ipc\.localhost\b)/)
      expect(value, directive).not.toMatch(/(^|\s)(https?:|\*)(\s|$)/)
    }
  })

  it('limits connections to the IPC bridge and blocks plugins and frames', () => {
    expect(csp['connect-src']).toBe("'self' ipc: http://ipc.localhost")
    expect(csp['object-src']).toBe("'none'")
    expect(csp['frame-src']).toBe("'none'")
    expect(csp['base-uri']).toBe("'self'")
    expect(csp['script-src']).toBe("'self'")
  })
})
