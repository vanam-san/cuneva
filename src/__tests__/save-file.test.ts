import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { downloadDataUrl, downloadText } from '@/lib/export'

const toast = vi.hoisted(() => ({ success: vi.fn(), error: vi.fn() }))
vi.mock('vue-sonner', () => ({ toast }))

/** Every command the app called, with the body and headers it sent. */
const calls: { cmd: string; body: unknown; headers: Record<string, string> }[] = []

function mockSave(path: string | null, fail?: string) {
  mockIPC((cmd) => {
    if (cmd === 'plugin:dialog|save') return path
    // Rust errors arrive as text.
    if (cmd === 'file_save' && fail) return Promise.reject(fail)
    return null
  })
  const internals = (window as unknown as { __TAURI_INTERNALS__: { invoke: (...a: unknown[]) => unknown } }).__TAURI_INTERNALS__
  const invoke = internals.invoke
  internals.invoke = (cmd, body, options) => {
    calls.push({ cmd: cmd as string, body, headers: (options as { headers?: Record<string, string> })?.headers ?? {} })
    return invoke(cmd, body, options)
  }
}

const saves = () => calls.filter((c) => c.cmd === 'file_save')

describe('saving charts and report CSV files', () => {
  afterEach(() => {
    clearMocks()
    calls.length = 0
    vi.clearAllMocks()
  })

  it('hands the text and the chosen place to Rust, and writes nothing itself', async () => {
    const path = '/home/me/₹ spending & 100%.csv'
    mockSave(path)
    expect(await downloadText('spending.csv', 'Café,₹1\r\n')).toBe(path)
    expect(saves()).toHaveLength(1)
    expect(new TextDecoder().decode(saves()[0]!.body as Uint8Array)).toBe('Café,₹1\r\n')
    expect(saves()[0]!.headers.target).toMatch(/^[\x21-\x7e]+$/)
    expect(decodeURIComponent(saves()[0]!.headers.target!)).toBe(path)
    expect(calls.filter((c) => c.cmd.startsWith('plugin:fs|'))).toEqual([])
    expect(toast.success).toHaveBeenCalledOnce()
  })

  it('hands over an image byte for byte', async () => {
    mockSave('/home/me/chart.png')
    await downloadDataUrl('chart.png', `data:image/png;base64,${btoa('\x89PNG\x00\xff')}`)
    expect([...(saves()[0]!.body as Uint8Array)]).toEqual([0x89, 0x50, 0x4e, 0x47, 0, 0xff])
  })

  it('saves nothing when the dialog is cancelled', async () => {
    mockSave(null)
    expect(await downloadText('a.csv', 'x')).toBeNull()
    expect(saves()).toEqual([])
  })

  it('says so when the file could not be saved', async () => {
    mockSave('/full/a.csv', 'file system error: No space left on device')
    expect(await downloadText('a.csv', 'x')).toBeNull()
    expect(toast.success).not.toHaveBeenCalled()
    expect(toast.error).toHaveBeenCalledWith('Could not save the file', { description: 'file system error: No space left on device' })
  })
})
