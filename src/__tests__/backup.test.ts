import { readFileSync } from 'node:fs'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { toast } from 'vue-sonner'
import { useBackupDuties } from '@/composables/useBackupDuties'
import BackupPage from '@/pages/backup/BackupPage.vue'
import { buildRoutes } from '@/router/routes'
import { DEFAULT_AUTO_LOCK, type AccessDetails } from '@/services/access'
import {
  BACKUP_REMINDER_TOAST,
  backupApi,
  backupFileName,
  describeContents,
  formatBytes,
  pageReload,
  takeRestoredMessage,
  type BackupStatus,
  type LocalBackup,
} from '@/services/backup'
import { isSystemDialogOpen } from '@/services/native'
import { useAccessStore } from '@/stores/access'

const read = (p: string) => readFileSync(p, 'utf8')

type Call = { cmd: string; args: Record<string, unknown> }

const SUMMARY = {
  appVersion: '0.1.0',
  schemaVersion: 1,
  dbId: '0193b3c4-0000-7000-8000-000000000000',
  createdAt: '2026-12-01T10:00:00Z',
  platform: 'android',
  accounts: 2,
  transactions: 1,
  sizeBytes: 2048,
  encrypted: false,
}

const AUTO: LocalBackup = {
  id: 'auto/auto-0001796000000000-0193b3c4-0000-7000-8000-000000000001.cunevabak',
  kind: 'auto',
  fileName: 'auto-0001796000000000-0193b3c4-0000-7000-8000-000000000001.cunevabak',
  createdMs: 1_796_000_000_000,
  appVersion: '0.1.0',
  schemaVersion: 1,
  sizeBytes: 4096,
  encrypted: false,
}

const SEALED: LocalBackup = {
  ...AUTO,
  id: 'safety/safety-0001796000000001-0193b3c4-0000-7000-8000-000000000002.cunevabak',
  kind: 'safety',
  fileName: 'safety-0001796000000001-0193b3c4-0000-7000-8000-000000000002.cunevabak',
  createdMs: 1_796_000_000_000 + 2 * 60 * 60 * 1000,
  appVersion: null,
  schemaVersion: null,
  encrypted: true,
}

const BACKUP_PW = 'my backup secret'

/**
 * A fake Rust backup module behind mocked IPC: unlocked with `password`, two kept backups (one
 * encrypted). With `encryptedFile`, the picked file is encrypted with `BACKUP_PW`.
 */
function mockBackups(
  opts: { status?: Partial<BackupStatus>; autoDue?: boolean; encryptedFile?: boolean; noAdminPassword?: boolean } = {},
) {
  const password = 'right password'
  const access: AccessDetails = {
    state: opts.noAdminPassword ? 'unlocked' : 'locked',
    retryAfterSeconds: 0,
    failedAttempts: 0,
    autoLock: { ...DEFAULT_AUTO_LOCK },
    damagedFileMoved: false,
    hasPassword: !opts.noAdminPassword,
  }
  const status: BackupStatus = {
    lastExportMs: null,
    lastAutoMs: AUTO.createdMs,
    reminderDue: false,
    warningAcknowledged: false,
    encrypted: false,
    hasBackupPassword: false,
    autoEnabled: false,
    choiceMade: false,
    autoKeep: 7,
    safetyKeep: 3,
    ...opts.status,
  }
  const calls: Call[] = []
  const openBackup = (backupPassword: unknown, encrypted: boolean) => {
    if (!encrypted) return SUMMARY
    if (backupPassword == null) throw 'backup password needed: this backup is encrypted; enter its backup password'
    if (backupPassword !== BACKUP_PW) throw 'wrong backup password: that is not the password this backup was made with'
    return { ...SUMMARY, encrypted: true }
  }
  mockIPC((cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>
    calls.push({ cmd, args })
    const gate = () => {
      if (access.state !== 'unlocked') throw 'locked: unlock Cuneva to continue'
    }
    switch (cmd) {
      case 'access_status':
        return { ...access }
      case 'access_lock':
        access.state = 'locked'
        return { ...access }
      case 'access_unlock':
        if (args.password !== password) throw 'wrong password: that is not the admin password'
        access.state = 'unlocked'
        return { ...access }
      case 'backup_status':
        gate()
        return { ...status }
      case 'backup_list':
        gate()
        return [AUTO, SEALED]
      case 'backup_auto':
        gate()
        return opts.autoDue ? { ...AUTO, id: 'auto/new', fileName: 'new' } : null
      case 'backup_set_encryption':
        gate()
        if (args.enabled) {
          if (args.password == null && !status.hasBackupPassword) throw 'invalid input: set a backup password first'
          status.hasBackupPassword = true
          status.encrypted = true
        } else {
          status.encrypted = false
          status.warningAcknowledged = true
        }
        status.choiceMade = true
        return { ...status }
      case 'backup_set_auto':
        gate()
        if (args.enabled && !status.choiceMade) throw 'invalid input: choose whether backups are encrypted first'
        status.autoEnabled = args.enabled as boolean
        return { ...status }
      case 'plugin:dialog|save':
        return 'content://com.android.externalstorage.documents/document/primary%3ADownload%2Fb.cunevabak'
      case 'plugin:dialog|open':
        return 'content://com.android.providers.downloads.documents/document/7'
      case 'backup_export':
        gate()
        if (!status.choiceMade) throw 'invalid input: choose whether backups are encrypted first'
        status.lastExportMs = Date.now()
        return { ...SUMMARY, encrypted: status.encrypted }
      case 'backup_export_local':
        gate()
        return null
      case 'backup_inspect':
        gate()
        return openBackup(args.backupPassword, !!opts.encryptedFile)
      case 'backup_restore':
        gate()
        if (access.hasPassword && args.password !== password) throw 'wrong password: that is not the admin password'
        return openBackup(args.backupPassword, !!opts.encryptedFile)
      case 'backup_restore_local': {
        gate()
        if (args.password !== password) throw 'wrong password: that is not the admin password'
        return openBackup(args.backupPassword, args.id === SEALED.id)
      }
      case 'plugin:log|log':
        return null
      default:
        throw new Error(`unexpected command ${cmd}`)
    }
  })
  return { calls, status, password }
}

function appRouter() {
  return createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
}

async function mountPage() {
  const router = appRouter()
  await router.push('/backup')
  const page = mount(BackupPage, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return page
}

const button = (page: ReturnType<typeof mount>, text: string) =>
  page.findAll('button').find((b) => b.text().includes(text))

/** The open dialog (dialogs are teleported to the body). */
const dialog = () => document.body.querySelector('[role="dialog"]') as HTMLElement | null

function dialogButton(text: string): HTMLButtonElement {
  const found = [...(dialog()?.querySelectorAll('button') ?? [])].find((b) => b.textContent?.includes(text))
  if (!found) throw new Error(`no dialog button "${text}"`)
  return found as HTMLButtonElement
}

async function type(selector: string, value: string) {
  const input = document.body.querySelector(selector) as HTMLInputElement
  if (!input) throw new Error(`no ${selector}`)
  input.value = value
  input.dispatchEvent(new Event('input'))
  await flushPromises()
}

async function submit(formId: string) {
  ;(document.getElementById(formId) as HTMLFormElement).dispatchEvent(new Event('submit'))
  await flushPromises()
}

async function click(el: HTMLElement) {
  el.click()
  await flushPromises()
}

const backupCalls = (backend: { calls: Call[] }) =>
  backend.calls.map((c) => c.cmd).filter((c) => c.startsWith('backup_') || c.startsWith('plugin:dialog'))

beforeEach(() => setActivePinia(createPinia()))
afterEach(() => {
  clearMocks()
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__
  document.body.innerHTML = ''
  vi.restoreAllMocks()
})

describe('backup helpers', () => {
  it('names exported files with the local date and time', () => {
    expect(backupFileName(new Date(2026, 11, 6, 9, 5))).toBe('Cuneva_backup_2026-12-06_0905.cunevabak')
  })

  it('formats sizes and contents for people', () => {
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(17_445)).toBe('17 KB')
    expect(formatBytes(1536)).toBe('1.5 KB')
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MB')
    expect(describeContents({ accounts: 1, transactions: 0 })).toBe('1 account, 0 transactions')
    expect(describeContents({ accounts: 3, transactions: 1 })).toBe('3 accounts, 1 transaction')
  })

  it('wraps every backup command, each registered and granted', () => {
    const source = read('src/services/backup.ts')
    const invoked = [...source.matchAll(/invoke<[^>]+>\('([a-z_]+)'/g)].map((m) => m[1]!)
    expect(invoked.length).toBe(Object.keys(backupApi).length)
    const build = read('src-tauri/build.rs')
    const capability = read('src-tauri/capabilities/default.json')
    const lib = read('src-tauri/src/lib.rs')
    for (const command of invoked) {
      expect(build, command).toContain(`"${command}"`)
      expect(capability, command).toContain(`"allow-${command.replaceAll('_', '-')}"`)
      expect(lib, command).toContain(`commands::backup::${command},`)
    }
  })

  it('never asks the Android picker to filter by the unknown extension', () => {
    const native = read('src/services/native.ts')
    expect(native).toMatch(/filters: isMobilePlatform\(\) \? undefined : filters/)
  })
})

describe('Backup page', () => {
  async function unlocked(opts?: Parameters<typeof mockBackups>[0]) {
    const backend = mockBackups(opts)
    const access = useAccessStore()
    await access.init()
    await access.unlock(backend.password)
    return backend
  }

  it('asks to choose encryption before the first export; unencrypted needs the tick', async () => {
    const backend = await unlocked()
    const page = await mountPage()
    expect(page.text()).toContain('Choose before your first backup')
    await button(page, 'Export backup')!.trigger('click')
    await flushPromises()
    expect(dialog()!.textContent).toContain('Encrypt your backups?')
    expect(dialogButton('Continue without encryption').disabled).toBe(true)

    await click(document.getElementById('understood')!)
    expect(dialogButton('Continue without encryption').disabled).toBe(false)
    await click(dialogButton('Continue without encryption'))

    expect(backupCalls(backend)).toEqual([
      'backup_status',
      'backup_list',
      'backup_set_encryption',
      'plugin:dialog|save',
      'backup_export',
      'backup_status',
      'backup_list',
    ])
    expect(backend.calls.find((c) => c.cmd === 'backup_set_encryption')!.args).toEqual({ enabled: false, password: null })
    const save = backend.calls.find((c) => c.cmd === 'plugin:dialog|save')!.args as { options: { defaultPath: string } }
    expect(save.options.defaultPath).toMatch(/^Cuneva_backup_\d{4}-\d{2}-\d{2}_\d{4}\.cunevabak$/)
    expect(backend.calls.find((c) => c.cmd === 'backup_export')!.args.target).toMatch(/^content:\/\//)
    expect(page.text()).toContain('Not encrypted')
    expect(isSystemDialogOpen()).toBe(false)
    page.unmount()
  })

  it('sets the backup password once, checking it twice, then exports encrypted', async () => {
    const backend = await unlocked()
    const page = await mountPage()
    await button(page, 'Export backup')!.trigger('click')
    await flushPromises()
    await click(dialogButton('Set a backup password'))
    expect(dialog()!.textContent).toContain('cannot be opened by anyone, including you')

    await type('#backup-password', 'short')
    await submit('backup-password-form')
    expect(dialog()!.textContent).toContain('Use at least 8 characters.')
    await type('#backup-password', BACKUP_PW)
    await type('#backup-password-repeat', 'something else')
    await submit('backup-password-form')
    expect(document.getElementById('backup-password-mismatch')).not.toBeNull()
    expect(backend.calls.some((c) => c.cmd === 'backup_set_encryption')).toBe(false)

    await type('#backup-password-repeat', BACKUP_PW)
    await submit('backup-password-form')
    expect(backend.calls.find((c) => c.cmd === 'backup_set_encryption')!.args).toEqual({
      enabled: true,
      password: BACKUP_PW,
    })
    expect(backupCalls(backend).slice(-4)).toEqual(['plugin:dialog|save', 'backup_export', 'backup_status', 'backup_list'])
    // The password goes to Rust once, to make the key; never with an export.
    const withPassword = backend.calls.filter((c) => JSON.stringify(c.args).includes(BACKUP_PW))
    expect(withPassword.map((c) => c.cmd)).toEqual(['backup_set_encryption'])
    expect(page.text()).toContain('Change backup password')
    expect((page.find('#encrypt-backups').attributes('aria-checked'))).toBe('true')
    page.unmount()
  })

  it('switches encryption off after the warning, and on again without a new password', async () => {
    const backend = await unlocked({ status: { encrypted: true, hasBackupPassword: true, choiceMade: true } })
    const page = await mountPage()
    await page.find('#encrypt-backups').trigger('click')
    await flushPromises()
    expect(dialog()!.textContent).toContain('Stop encrypting backups?')
    expect(dialog()!.textContent).not.toContain('Set a backup password')
    await click(document.getElementById('understood')!)
    await click(dialogButton('Stop encrypting'))
    expect(page.find('#encrypt-backups').attributes('aria-checked')).toBe('false')

    await page.find('#encrypt-backups').trigger('click')
    await flushPromises()
    expect(dialog()).toBeNull()
    const sets = backend.calls.filter((c) => c.cmd === 'backup_set_encryption').map((c) => c.args)
    expect(sets).toEqual([
      { enabled: false, password: null },
      { enabled: true, password: null },
    ])
    expect(page.find('#encrypt-backups').attributes('aria-checked')).toBe('true')
    page.unmount()
  })

  it('turns on automatic backups only after the encryption choice', async () => {
    const backend = await unlocked({ autoDue: true })
    const page = await mountPage()
    await page.find('#auto-backups').trigger('click')
    await flushPromises()
    expect(dialog()!.textContent).toContain('Encrypt your backups?')
    expect(backend.calls.some((c) => c.cmd === 'backup_set_auto')).toBe(false)

    await click(document.getElementById('understood')!)
    await click(dialogButton('Continue without encryption'))
    expect(backupCalls(backend).slice(2)).toEqual(['backup_set_encryption', 'backup_set_auto', 'backup_auto', 'backup_list'])
    expect(page.find('#auto-backups').attributes('aria-checked')).toBe('true')
    page.unmount()
  })

  it('lists backups kept on this device, marking encrypted ones', async () => {
    await unlocked({ status: { choiceMade: true, warningAcknowledged: true } })
    const page = await mountPage()
    expect(page.text()).toContain('Backups on this device')
    expect(page.text()).toContain('Automatic')
    expect(page.text()).toContain('Before a restore')
    expect(page.text()).toContain('4.0 KB · app 0.1.0')
    const items = page.findAll('li')
    expect(items[1]!.text()).toContain('Encrypted')
    expect(items[1]!.text()).not.toContain('app ')
    page.unmount()
  })

  it('restores a picked file after the admin password, then reloads', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    const dismiss = vi.spyOn(toast, 'dismiss')
    const backend = await unlocked({ status: { choiceMade: true } })
    const page = await mountPage()

    await button(page, 'Choose a backup file')!.trigger('click')
    await flushPromises()
    expect(dismiss).toHaveBeenCalledWith()
    expect(dialog()!.textContent).toContain('2 accounts, 1 transaction')
    expect(document.getElementById('restore-backup-password')).toBeNull()

    expect(dialog()!.textContent).toContain('This replaces everything')
    await type('#restore-password', backend.password)
    expect(dialogButton('Replace everything').disabled).toBe(true)
    await submit('restore-form')
    expect(backend.calls.some((c) => c.cmd === 'backup_restore')).toBe(false)

    await click(document.getElementById('replace-understood')!)
    expect(dialogButton('Replace everything').disabled).toBe(false)
    await type('#restore-password', 'wrong')
    await submit('restore-form')
    expect(document.getElementById('restore-error')?.textContent).toContain('That is not the admin password.')
    expect(reload).not.toHaveBeenCalled()

    await type('#restore-password', backend.password)
    await submit('restore-form')
    const call = backend.calls.find((c) => c.cmd === 'backup_restore' && c.args.password === backend.password)!
    expect(call.args.source).toBe('content://com.android.providers.downloads.documents/document/7')
    expect(call.args.backupPassword).toBeNull()
    expect(reload).toHaveBeenCalledOnce()
    expect(takeRestoredMessage()).toBe('Backup restored: 2 accounts, 1 transaction.')
    page.unmount()
  })

  it('restores without asking for an admin password when none is set', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    const backend = mockBackups({ status: { choiceMade: true }, noAdminPassword: true })
    await useAccessStore().init()
    const page = await mountPage()

    await button(page, 'Choose a backup file')!.trigger('click')
    await flushPromises()
    expect(dialog()!.textContent).toContain('2 accounts, 1 transaction')
    expect(document.getElementById('restore-password')).toBeNull()
    await submit('restore-form')
    expect(backend.calls.some((c) => c.cmd === 'backup_restore')).toBe(false)
    await click(document.getElementById('replace-understood')!)
    await submit('restore-form')
    expect(backend.calls.find((c) => c.cmd === 'backup_restore')!.args.password).toBe('')
    expect(reload).toHaveBeenCalledOnce()
    reload.mockRestore()
    page.unmount()
  })

  it('opens an encrypted file with its backup password before showing it', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    const backend = await unlocked({ encryptedFile: true, status: { choiceMade: true } })
    const page = await mountPage()
    await button(page, 'Choose a backup file')!.trigger('click')
    await flushPromises()
    expect(dialog()!.textContent).toContain('Open this backup')
    expect(dialog()!.textContent).not.toContain('accounts')

    await type('#open-backup-password', 'not it at all')
    await submit('open-form')
    expect(document.getElementById('open-error')?.textContent).toContain('That is not the password this backup was made with.')

    await type('#open-backup-password', BACKUP_PW)
    await submit('open-form')
    expect(dialog()!.textContent).toContain('Restore this backup?')
    expect(dialog()!.textContent).toContain('2 accounts, 1 transaction')
    expect(dialog()!.textContent).toMatch(/Encrypted\s*Yes/)

    await click(document.getElementById('replace-understood')!)
    await type('#restore-password', backend.password)
    await submit('restore-form')
    const call = backend.calls.find((c) => c.cmd === 'backup_restore')!
    expect(call.args.backupPassword).toBe(BACKUP_PW)
    expect(takeRestoredMessage()).toBe('Backup restored: 2 accounts, 1 transaction.')
    expect(reload).toHaveBeenCalledOnce()
    page.unmount()
  })

  it('restores an encrypted kept backup with both passwords', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    const backend = await unlocked({ status: { choiceMade: true } })
    const page = await mountPage()
    await page.find(`[aria-label="Restore the backup from ${new Date(SEALED.createdMs).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })}"]`).trigger('click')
    await flushPromises()
    expect(dialogButton('Replace everything').disabled).toBe(true)

    await click(document.getElementById('replace-understood')!)

    await type('#restore-backup-password', 'not it at all')
    await type('#restore-password', backend.password)
    await submit('restore-form')
    expect(document.getElementById('restore-backup-error')?.textContent).toContain('this backup was made with')
    expect(document.getElementById('restore-error')).toBeNull()
    expect(reload).not.toHaveBeenCalled()

    await type('#restore-backup-password', BACKUP_PW)
    await type('#restore-password', backend.password)
    await submit('restore-form')
    const last = backend.calls.filter((c) => c.cmd === 'backup_restore_local').at(-1)!
    expect(last.args).toMatchObject({ id: SEALED.id, password: backend.password, backupPassword: BACKUP_PW })
    expect(takeRestoredMessage()).toBe('Backup restored: 2 accounts, 1 transaction.')
    expect(reload).toHaveBeenCalledOnce()
    page.unmount()
  })

  it('shows the export reminder when it is due, and closes the reminder toast', async () => {
    await unlocked({ status: { reminderDue: true, choiceMade: true } })
    const dismiss = vi.spyOn(toast, 'dismiss')
    const page = await mountPage()
    expect(page.text()).toContain('You have not exported a backup yet')
    expect(dismiss).toHaveBeenCalledWith(BACKUP_REMINDER_TOAST)
    dismiss.mockRestore()
    page.unmount()
  })

  it('shows a browser-preview notice outside the app', async () => {
    const access = useAccessStore()
    await access.init()
    const page = await mountPage()
    expect(page.text()).toContain('Browser preview')
    expect(button(page, 'Export backup')!.attributes('disabled')).toBeDefined()
    expect(button(page, 'Choose a backup file')!.attributes('disabled')).toBeDefined()
    page.unmount()
  })
})

describe('backup duties after unlock', () => {
  const Host = defineComponent({
    setup() {
      useBackupDuties()
      return () => h('div')
    },
  })

  it('makes the automatic backup and reminds once per app start', async () => {
    const backend = mockBackups({ autoDue: true, status: { reminderDue: true } })
    const access = useAccessStore()
    await access.init()
    const router = appRouter()
    const host = mount(Host, { global: { plugins: [router] } })
    expect(backend.calls.some((c) => c.cmd === 'backup_auto')).toBe(false)

    await access.unlock(backend.password)
    await flushPromises()
    expect(backend.calls.filter((c) => c.cmd === 'backup_auto')).toHaveLength(1)
    expect(backend.calls.filter((c) => c.cmd === 'backup_status')).toHaveLength(1)

    // Lock and unlock again: another automatic-backup check, no second reminder.
    await access.lock()
    backend.calls.length = 0
    await access.unlock(backend.password)
    await flushPromises()
    expect(backend.calls.filter((c) => c.cmd === 'backup_auto')).toHaveLength(1)
    expect(backend.calls.filter((c) => c.cmd === 'backup_status')).toHaveLength(0)
    host.unmount()
  })
})
