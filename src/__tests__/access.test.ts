import { readFileSync } from 'node:fs'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { useAppLock } from '@/composables/useAppLock'
import { confirmState, settleConfirm } from '@/composables/useConfirm'
import { buildRoutes } from '@/router/routes'
import {
  accessErrorKind,
  accessErrorText,
  backgroundLockDue,
  DEFAULT_AUTO_LOCK,
  newPasswordProblem,
  normalizePassword,
  type AccessDetails,
} from '@/services/access'
import { reportError, setLockedErrorHandler } from '@/services/errors'
import { pageReload, takeRestoredMessage } from '@/services/backup'
import { isSystemDialogOpen, withSystemDialog } from '@/services/native'
import { chooseOption, selectField } from './selectHelpers'
import { useAccessStore } from '@/stores/access'
import SetupPage from '@/pages/access/SetupPage.vue'
import UnlockPage from '@/pages/access/UnlockPage.vue'
import SecuritySettings from '@/pages/settings/SecuritySettings.vue'

const read = (p: string) => readFileSync(p, 'utf8')

type Call = { cmd: string; args: Record<string, unknown> }

/** The picked backup file is encrypted with this backup password (null: not encrypted). */
let pickedBackupPassword: string | null = null
/** Setup runs on a device that already holds records (access.json was deleted). */
let existingData = false

/** A fake Rust access module behind mocked IPC, with the same rules as `access/mod.rs`. */
function mockAccess(initial: Partial<AccessDetails> & { password?: string } = {}) {
  const { password: initialPassword, ...rest } = initial
  let password = initialPassword ?? null
  const state: AccessDetails = {
    state: password ? 'locked' : 'needs-setup',
    retryAfterSeconds: 0,
    failedAttempts: 0,
    autoLock: { ...DEFAULT_AUTO_LOCK },
    damagedFileMoved: false,
    hasPassword: password !== null,
    ...rest,
  }
  const calls: Call[] = []
  mockIPC((cmd, payload) => {
    const args = (payload ?? {}) as Record<string, unknown>
    calls.push({ cmd, args })
    switch (cmd) {
      case 'access_status':
        return { ...state }
      case 'access_setup_options':
        return {
          currencies: [
            { code: 'INR', name: 'Indian Rupee', symbol: '₹', decimals: 2, enabled: true, isBase: true },
            { code: 'USD', name: 'US Dollar', symbol: '$', decimals: 2, enabled: false, isBase: false },
          ],
          existingData,
        }
      case 'access_setup':
        password = (args.password as string | null) ?? null
        state.hasPassword = password !== null
        state.state = 'unlocked'
        return { ...state }
      case 'access_unlock':
        if (state.retryAfterSeconds > 0) throw `retry later: too many wrong passwords; try again in ${state.retryAfterSeconds} s`
        if (args.password !== password) {
          state.failedAttempts++
          if (state.failedAttempts >= 5) state.retryAfterSeconds = 30
          throw 'wrong password: that is not the admin password'
        }
        state.failedAttempts = 0
        state.state = 'unlocked'
        return { ...state }
      case 'access_lock':
        if (state.hasPassword) state.state = 'locked'
        return { ...state }
      case 'access_touch':
        if (state.state !== 'unlocked') throw 'locked: unlock Cuneva to continue'
        return { ...state }
      case 'access_change_password':
        if (password !== null && args.current !== password) throw 'wrong password: that is not the admin password'
        password = args.newPassword as string
        state.hasPassword = true
        return { ...state }
      case 'access_remove_password':
        if (args.current !== password) throw 'wrong password: that is not the admin password'
        password = null
        state.hasPassword = false
        return { ...state }
      case 'access_set_auto_lock':
        state.autoLock = args.autoLock as AccessDetails['autoLock']
        return { ...state }
      case 'plugin:dialog|open':
        return 'content://com.android.providers.downloads.documents/document/42'
      case 'backup_inspect':
        if (state.state === 'locked') throw 'locked: unlock Cuneva to continue'
        if (pickedBackupPassword !== null) {
          if (args.backupPassword == null) throw 'backup password needed: this backup is encrypted; enter its backup password'
          if (args.backupPassword !== pickedBackupPassword)
            throw 'wrong backup password: that is not the password this backup was made with'
        }
        return {
          appVersion: '0.1.0',
          schemaVersion: 1,
          dbId: '0193b3c4-0000-7000-8000-000000000000',
          createdAt: '2026-12-01T10:00:00Z',
          platform: 'android',
          accounts: 3,
          transactions: 6,
          sizeBytes: 17445,
          encrypted: pickedBackupPassword !== null,
        }
      case 'access_setup_restore':
        if (state.state !== 'needs-setup') throw 'not saved: setup is already complete on this device'
        password = (args.password as string | null) ?? null
        state.hasPassword = password !== null
        state.state = 'unlocked'
        return { ...state }
      case 'plugin:log|log':
        return null
      default:
        throw new Error(`unexpected command ${cmd}`)
    }
  })
  return { calls, state, password: () => password }
}

function appRouter() {
  return createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
}

beforeEach(() => setActivePinia(createPinia()))
afterEach(() => {
  clearMocks()
  // clearMocks keeps the global; remove it so the next test can run as a plain browser.
  delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__
  setLockedErrorHandler(null)
  vi.useRealTimers()
})

describe('password rules and errors', () => {
  it('normalises to NFC, so the same text from two keyboards matches', () => {
    const decomposed = 'café au lait'
    expect(normalizePassword(decomposed)).toBe('café au lait')
  })

  it('checks length in characters, like Rust', () => {
    expect(newPasswordProblem('1234567')).toMatch(/at least 8/)
    expect(newPasswordProblem('12345678')).toBeNull()
    expect(newPasswordProblem('नमस्तेदुनि')).toBeNull()
    expect(newPasswordProblem('x'.repeat(1025))).toMatch(/too long/)
  })

  it('recognises the Rust error prefixes', () => {
    expect(accessErrorKind('locked: unlock Cuneva to continue')).toBe('locked')
    expect(accessErrorKind('wrong password: that is not the admin password')).toBe('wrong-password')
    expect(accessErrorKind('retry later: too many wrong passwords; try again in 30 s')).toBe('retry-later')
    expect(accessErrorKind('not saved: something')).toBeNull()
    expect(accessErrorText('wrong password: that is not the admin password')).toBe('That is not the admin password.')
    expect(accessErrorText('invalid input: the password needs at least 8 characters')).toBe('The password needs at least 8 characters.')
  })

  it('uses the same prefixes as src-tauri/src/error.rs', () => {
    const rust = read('src-tauri/src/error.rs')
    for (const prefix of ['locked:', 'wrong password:', 'retry later:']) expect(rust).toContain(`"${prefix}"`)
  })
})

describe('background lock timing', () => {
  const auto = DEFAULT_AUTO_LOCK
  it.each([
    [null, 60_000, auto, false, false],
    [0, 29_999, auto, false, false],
    [0, 30_000, auto, false, true],
    [0, 600_000, auto, true, false], // a file picker is open
    [0, 600_000, { ...auto, lockOnBackground: false }, false, false],
    [0, 0, { ...auto, backgroundGraceSeconds: 0 }, false, true],
  ] as const)('hidden at %s, now %s → %s', (hiddenAt, now, autoLock, dialog, due) => {
    expect(backgroundLockDue(hiddenAt, now, autoLock, dialog)).toBe(due)
  })

  it('marks a system dialog as open while it is shown', async () => {
    let seen = false
    await withSystemDialog(async () => {
      seen = isSystemDialogOpen()
    })
    expect(seen).toBe(true)
    expect(isSystemDialogOpen()).toBe(false)
    await expect(withSystemDialog(() => Promise.reject(new Error('cancelled')))).rejects.toThrow()
    expect(isSystemDialogOpen()).toBe(false)
  })
})

describe('access store', () => {
  it('stays inactive in a plain browser', async () => {
    const access = useAccessStore()
    await access.init()
    expect(access.status).toBe('inactive')
  })

  it('reads the state from Rust and sets up with an NFC password and the chosen currency', async () => {
    const backend = mockAccess()
    const access = useAccessStore()
    await access.init()
    expect(access.status).toBe('needs-setup')
    await access.setup('café au lait', 'USD')
    expect(access.status).toBe('unlocked')
    expect(backend.calls.find((c) => c.cmd === 'access_setup')!.args).toEqual({ password: 'café au lait', baseCurrency: 'USD' })
  })

  it('refreshes the failed-try count after a wrong password', async () => {
    mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    expect(access.status).toBe('locked')
    for (let i = 0; i < 5; i++) await expect(access.unlock('wrong')).rejects.toMatch(/wrong password/)
    expect(access.details?.failedAttempts).toBe(5)
    expect(access.retryAfterSeconds).toBe(30)
    await expect(access.unlock('right password')).rejects.toMatch(/retry later/)
    expect(access.status).toBe('locked')
  })

  it('tells listeners when the app locks, so data can be cleared', async () => {
    mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    const cleared = vi.fn()
    const stop = access.onLock(cleared)
    await access.unlock('right password')
    expect(cleared).not.toHaveBeenCalled()
    await access.lock()
    expect(cleared).toHaveBeenCalledTimes(1)
    await access.unlock('right password')
    access.markLocked()
    expect(access.status).toBe('locked')
    expect(cleared).toHaveBeenCalledTimes(2)
    stop()
  })

  it('turns a Locked error into the lock screen instead of an error toast', async () => {
    mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    await access.unlock('right password')
    setLockedErrorHandler(() => access.markLocked())
    reportError('locked: unlock Cuneva to continue', 'Loading accounts failed')
    expect(access.status).toBe('locked')
  })
})

describe('app lock in the UI', () => {
  async function mountLock() {
    const router = appRouter()
    const Host = defineComponent({
      setup() {
        useAppLock()
        return () => h('div')
      },
    })
    await router.push('/budget')
    const wrapper = mount(Host, { global: { plugins: [router] } })
    return { router, wrapper }
  }

  function setVisibility(state: 'hidden' | 'visible') {
    Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
  }

  it('moves to the unlock screen when the app locks', async () => {
    mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    await access.unlock('right password')
    const { router } = await mountLock()
    await access.lock()
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/unlock')
  })

  it('locks after the idle time and reports activity to Rust before that', async () => {
    vi.useFakeTimers()
    const backend = mockAccess({ password: 'right password', autoLock: { ...DEFAULT_AUTO_LOCK, idleMinutes: 1 } })
    const access = useAccessStore()
    await access.init()
    await access.unlock('right password')
    await mountLock()

    await vi.advanceTimersByTimeAsync(25_000)
    window.dispatchEvent(new Event('pointerdown'))
    await vi.advanceTimersByTimeAsync(10_000)
    expect(backend.calls.some((c) => c.cmd === 'access_touch')).toBe(true)
    expect(access.status).toBe('unlocked')

    await vi.advanceTimersByTimeAsync(60_000)
    expect(access.status).toBe('locked')
  })

  it('locks in the background after the grace period, but not while a file picker is open', async () => {
    vi.useFakeTimers()
    mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    await access.unlock('right password')
    await mountLock()

    // A file picker: no lock, however long it stays open.
    let close!: () => void
    const picking = withSystemDialog(() => new Promise<void>((resolve) => (close = resolve)))
    setVisibility('hidden')
    await vi.advanceTimersByTimeAsync(120_000)
    close()
    await picking
    setVisibility('visible')
    await flushPromises()
    expect(access.status).toBe('unlocked')

    // A short switch to another app: no lock.
    setVisibility('hidden')
    await vi.advanceTimersByTimeAsync(10_000)
    setVisibility('visible')
    await flushPromises()
    expect(access.status).toBe('unlocked')

    // Longer than the grace period: locked, even if timers were paused in the background.
    setVisibility('hidden')
    vi.setSystemTime(Date.now() + 31_000)
    setVisibility('visible')
    await flushPromises()
    expect(access.status).toBe('locked')
  })
})

describe('lock screens', () => {
  async function mountPage(component: object, path: string) {
    const router = appRouter()
    await router.push(path)
    return mount(component, { global: { plugins: [router] }, attachTo: document.body })
  }

  it('unlock: shows the wrong-password message and the retry countdown', async () => {
    vi.useFakeTimers()
    mockAccess({ password: 'right password', failedAttempts: 4 })
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(UnlockPage, '/unlock')

    await page.find('input#unlock-password').setValue('wrong')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(page.find('#unlock-error').text()).toContain('That is not the admin password.')
    expect(page.text()).toContain('Try again in 30 s')
    expect(page.find('button[type="submit"]').attributes('disabled')).toBeDefined()

    await vi.advanceTimersByTimeAsync(3000)
    expect(page.text()).toContain('Try again in 27 s')
    page.unmount()
  })

  it('unlock: opens the app with the right password', async () => {
    mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(UnlockPage, '/unlock')
    await page.find('input#unlock-password').setValue('right password')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(access.status).toBe('unlocked')
    page.unmount()
  })

  it('setup: refuses a short or mismatched password, then sets up', async () => {
    const backend = mockAccess()
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(SetupPage, '/setup')
    await flushPromises()

    await page.findAll('button').find((b) => b.text().includes('Start fresh'))!.trigger('click')
    expect(selectField('base-currency')).not.toBeNull()
    await chooseOption('base-currency', 'USD — US Dollar')
    await page.findAll('button').find((b) => b.text().includes('Next'))!.trigger('click')

    await page.find('input#new-password').setValue('short')
    expect(page.find('#new-password-hint').text()).toMatch(/at least 8/)
    await page.find('input#new-password').setValue('a long password')
    await page.find('input#confirm-password').setValue('a long passwore')
    expect(page.text()).toContain('The passwords do not match.')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(backend.calls.some((c) => c.cmd === 'access_setup')).toBe(false)

    await page.find('input#confirm-password').setValue('a long password')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(backend.calls.find((c) => c.cmd === 'access_setup')!.args).toEqual({ password: 'a long password', baseCurrency: 'USD' })
    expect(access.status).toBe('unlocked')
    page.unmount()
  })

  it('setup: restores a backup and sets a new password', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    const backend = mockAccess()
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(SetupPage, '/setup')
    await flushPromises()

    const restore = page.findAll('button').find((b) => b.text().includes('Restore from a backup'))!
    expect(restore.attributes('disabled')).toBeUndefined()
    await restore.trigger('click')
    expect(page.text()).toContain('Backup')
    const next = () => page.findAll('button').find((b) => b.text().includes('Next'))!
    expect(next().attributes('disabled')).toBeDefined()

    await page.findAll('button').find((b) => b.text().includes('Choose a backup file'))!.trigger('click')
    await flushPromises()
    expect(page.text()).toContain('3 accounts, 6 transactions')
    expect(isSystemDialogOpen()).toBe(false)
    await next().trigger('click')
    expect(page.text()).toContain('Backups never hold the admin password')

    await page.find('input#new-password').setValue('a new password')
    await page.find('input#confirm-password').setValue('a new password')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(backend.calls.find((c) => c.cmd === 'access_setup_restore')!.args).toEqual({
      source: 'content://com.android.providers.downloads.documents/document/42',
      password: 'a new password',
      backupPassword: null,
    })
    expect(backend.calls.some((c) => c.cmd === 'access_setup')).toBe(false)
    // The page reloads at once: the store stays as it was, so no unlock work starts whose replies
    // would land in the reloading page. The reloaded page reads "unlocked" from Rust.
    expect(access.status).toBe('needs-setup')
    const after = backend.calls.slice(backend.calls.findIndex((c) => c.cmd === 'access_setup_restore') + 1)
    expect(after.map((c) => c.cmd)).toEqual([])
    expect(reload).toHaveBeenCalledOnce()
    expect(takeRestoredMessage()).toBe('Backup restored: 3 accounts, 6 transactions.')
    reload.mockRestore()
    page.unmount()
  })

  it('setup: asks for a tick before a backup replaces records already on the device', async () => {
    existingData = true
    try {
      mockAccess()
      await useAccessStore().init()
      const page = await mountPage(SetupPage, '/setup')
      await flushPromises()
      const button = (text: string) => page.findAll('button').find((b) => b.text().includes(text))!
      await button('Restore from a backup').trigger('click')
      await button('Choose a backup file').trigger('click')
      await flushPromises()
      expect(page.text()).toContain('This replaces everything')
      expect(button('Next').attributes('disabled')).toBeDefined()
      await page.find('#replace-understood').trigger('click')
      expect(button('Next').attributes('disabled')).toBeUndefined()
      // The tick was for that file: another one needs its own.
      await button('Choose another file').trigger('click')
      await flushPromises()
      expect(page.text()).toContain('This replaces everything')
      expect(button('Next').attributes('disabled')).toBeDefined()
      page.unmount()
    } finally {
      existingData = false
    }
  })

  it('setup: an encrypted backup is opened with its backup password first', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    pickedBackupPassword = 'the backup password'
    try {
      const backend = mockAccess()
      const access = useAccessStore()
      await access.init()
      const page = await mountPage(SetupPage, '/setup')
      await flushPromises()
      await page.findAll('button').find((b) => b.text().includes('Restore from a backup'))!.trigger('click')
      await page.findAll('button').find((b) => b.text().includes('Choose a backup file'))!.trigger('click')
      await flushPromises()
      expect(page.text()).toContain('This backup is encrypted.')
      expect(page.text()).not.toContain('3 accounts')
      const next = () => page.findAll('button').find((b) => b.text().includes('Next'))!
      expect(next().attributes('disabled')).toBeDefined()

      const field = () => page.find('input#setup-backup-password')
      await field().setValue('a wrong guess')
      field().element.closest('form')!.dispatchEvent(new Event('submit'))
      await flushPromises()
      expect(page.find('#setup-open-error').text()).toContain('That is not the password this backup was made with.')

      await field().setValue('the backup password')
      field().element.closest('form')!.dispatchEvent(new Event('submit'))
      await flushPromises()
      expect(page.text()).toContain('3 accounts, 6 transactions')
      expect(page.text()).toMatch(/Encrypted\s*Yes/)
      await next().trigger('click')

      await page.find('input#new-password').setValue('a new password')
      await page.find('input#confirm-password').setValue('a new password')
      await page.find('form').trigger('submit')
      await flushPromises()
      expect(backend.calls.find((c) => c.cmd === 'access_setup_restore')!.args).toEqual({
        source: 'content://com.android.providers.downloads.documents/document/42',
        password: 'a new password',
        backupPassword: 'the backup password',
      })
      expect(reload).toHaveBeenCalledOnce()
      page.unmount()
    } finally {
      pickedBackupPassword = null
      reload.mockRestore()
    }
  })

  it('security settings: changes the password and the auto-lock', async () => {
    const backend = mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    await access.unlock('right password')
    const page = await mountPage(SecuritySettings, '/settings/security')

    await page.find('input#current-password').setValue('wrong password')
    await page.find('input#next-password').setValue('brand new password')
    await page.find('input#repeat-password').setValue('brand new password')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(page.text()).toContain('That is not the admin password.')

    await page.find('input#current-password').setValue('right password')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(backend.password()).toBe('brand new password')

    await chooseOption('idle-lock', 'After 15 minutes')
    await flushPromises()
    expect(access.autoLock.idleMinutes).toBe(15)
    page.unmount()
  })

  it('setup: skipping the password warns first, then sets up without one', async () => {
    const backend = mockAccess()
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(SetupPage, '/setup')
    await flushPromises()
    await page.findAll('button').find((b) => b.text().includes('Start fresh'))!.trigger('click')
    await page.findAll('button').find((b) => b.text().includes('Next'))!.trigger('click')
    const skip = () => page.findAll('button').find((b) => b.text().includes('Skip for now'))!

    // Cancelling the warning changes nothing.
    await skip().trigger('click')
    expect(confirmState.open).toBe(true)
    expect(confirmState.description).toContain('anyone who can use this device can open Cuneva')
    settleConfirm(false)
    await flushPromises()
    expect(backend.calls.some((c) => c.cmd === 'access_setup')).toBe(false)

    await skip().trigger('click')
    settleConfirm(true)
    await flushPromises()
    expect(backend.calls.find((c) => c.cmd === 'access_setup')!.args).toEqual({ password: null, baseCurrency: 'INR' })
    expect(access.status).toBe('unlocked')
    expect(access.hasPassword).toBe(false)
    // Without a password the app does not lock.
    await access.lock()
    expect(backend.calls.some((c) => c.cmd === 'access_lock')).toBe(false)
    expect(access.status).toBe('unlocked')
    page.unmount()
  })

  it('setup: a backup can be restored without setting a password', async () => {
    const reload = vi.spyOn(pageReload, 'reload').mockImplementation(() => undefined)
    const backend = mockAccess()
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(SetupPage, '/setup')
    await flushPromises()
    await page.findAll('button').find((b) => b.text().includes('Restore from a backup'))!.trigger('click')
    await page.findAll('button').find((b) => b.text().includes('Choose a backup file'))!.trigger('click')
    await flushPromises()
    await page.findAll('button').find((b) => b.text().includes('Next'))!.trigger('click')
    await page.findAll('button').find((b) => b.text().includes('Skip for now'))!.trigger('click')
    settleConfirm(true)
    await flushPromises()
    expect(backend.calls.find((c) => c.cmd === 'access_setup_restore')!.args).toMatchObject({ password: null, backupPassword: null })
    expect(reload).toHaveBeenCalledOnce()
    reload.mockRestore()
    page.unmount()
  })

  it('security settings: without a password, offers to set one and hides the lock controls', async () => {
    const backend = mockAccess({ hasPassword: false, state: 'unlocked' })
    const access = useAccessStore()
    await access.init()
    const page = await mountPage(SecuritySettings, '/settings/security')
    expect(page.text()).toContain('No admin password')
    expect(page.text()).toContain('Set an admin password')
    expect(page.find('#idle-lock').exists()).toBe(false)
    expect(page.find('input#current-password').exists()).toBe(false)
    expect(page.text()).not.toContain('Remove the admin password')

    await page.find('input#next-password').setValue('my first password')
    await page.find('input#repeat-password').setValue('my first password')
    await page.find('form').trigger('submit')
    await flushPromises()
    expect(backend.calls.find((c) => c.cmd === 'access_change_password')!.args).toEqual({ current: '', newPassword: 'my first password' })
    expect(backend.password()).toBe('my first password')
    expect(access.hasPassword).toBe(true)
    expect(page.find('#idle-lock').exists()).toBe(true)
    expect(page.text()).toContain('Remove the admin password')
    page.unmount()
  })

  it('security settings: removes the password with the current one, after a warning', async () => {
    const backend = mockAccess({ password: 'right password' })
    const access = useAccessStore()
    await access.init()
    await access.unlock('right password')
    const page = await mountPage(SecuritySettings, '/settings/security')
    const field = () => page.find('input#remove-current-password')
    const submit = () => field().element.closest('form')!.dispatchEvent(new Event('submit'))

    await field().setValue('wrong password')
    submit()
    await flushPromises()
    expect(confirmState.title).toBe('Remove the admin password?')
    settleConfirm(true)
    await flushPromises()
    expect(page.find('#remove-password-error').text()).toContain('That is not the admin password.')
    expect(access.hasPassword).toBe(true)

    // Cancelling keeps the password.
    await field().setValue('right password')
    submit()
    await flushPromises()
    settleConfirm(false)
    await flushPromises()
    expect(backend.calls.filter((c) => c.cmd === 'access_remove_password')).toHaveLength(1)

    await field().setValue('right password')
    submit()
    await flushPromises()
    settleConfirm(true)
    await flushPromises()
    expect(backend.password()).toBeNull()
    expect(access.hasPassword).toBe(false)
    expect(page.text()).toContain('No admin password')
    expect(page.find('#idle-lock').exists()).toBe(false)
    page.unmount()
  })

  it('show a browser-preview notice and keep the lock controls disabled outside the app', async () => {
    const access = useAccessStore()
    await access.init()
    for (const [component, path] of [[UnlockPage, '/unlock'], [SecuritySettings, '/settings/security']] as const) {
      const page = await mountPage(component, path)
      expect(page.text()).toContain('Browser preview')
      expect(page.find('button[type="submit"]').attributes('disabled')).toBeDefined()
      page.unmount()
    }
  })
})

describe('Rust gating (source checks)', () => {
  const src = (p: string) => read(`src-tauri/src/${p}`)

  it('ledger and planning commands reach data only through the gated connection', () => {
    for (const file of ['commands/ledger.rs', 'commands/planning.rs']) {
      const code = src(file)
      expect(code).toContain('type Db<\'a> = State<\'a, Vault>;')
      expect(code).not.toMatch(/prefs_conn|setup_conn|State<'_, Database>|Database>/)
    }
  })

  it('only the settings commands use the ungated preferences connection', () => {
    const files = ['commands/access.rs', 'commands/app.rs', 'commands/backup.rs', 'commands/ledger.rs', 'commands/planning.rs', 'commands/alerts.rs']
    for (const f of files) expect(src(f), f).not.toContain('prefs_conn')
    expect(src('commands/db.rs')).not.toMatch(/vault\.conn\(\)/)
  })

  it('backup commands check the lock before touching data or files', () => {
    const code = src('commands/backup.rs')
    expect(code).not.toMatch(/setup_conn|State<'_, Database>/)
    // Every command body starts with a lock or setup check (or takes the gated connection).
    const bodies = [...code.matchAll(/pub fn (\w+)\([^)]*\)[^{]*\{\n([^\n]*)/g)]
    expect(bodies.length).toBe(11)
    for (const [, name, first] of bodies) {
      expect(first, name).toMatch(/require_unlocked|require_setup|require_unlocked_or_setup|vault\.conn\(\)/)
    }
  })

  it('manages the database only inside the Vault', () => {
    const lib = src('lib.rs')
    expect(lib).toContain('app.manage(Vault::new(db, access))')
    expect(lib).not.toMatch(/app\.manage\(db\)/)
  })

  it('keeps the verifier out of the data file', () => {
    const access = src('access/store.rs')
    expect(access).toContain('pub const ACCESS_FILE_NAME: &str = "access.json"')
    for (const f of ['database/migrations.rs', 'database/repo/meta.rs']) expect(src(f)).not.toMatch(/argon2|verifier/i)
  })
})
