/**
 * Headless native smoke test for the Linux build (Docker toolchain):
 *
 *   ./scripts/docker.ps1 bun run smoke:native            # builds a debug binary first
 *   ./scripts/docker.ps1 bun run smoke:native --no-build
 *
 * Launches the real app twice under Xvfb through tauri-driver (WebDriver) with
 * a fresh, temporary data directory, and checks that the UI mounts, settings
 * storage works over IPC, removed commands and permissions are refused, the tray
 * responds, and data written in the first launch is still there in the second.
 * Screenshots go to test-results/.
 *
 * Not covered here: real tray clicks (no tray host), Windows and Android.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { buildDebugBinary, ensureDisplay, ROOT, Session, sleep, waitFor, waitForApp, withTauriDriver } from './lib/tauri-webdriver'

ensureDisplay(import.meta.path)

const results: { name: string; ok: boolean; detail: string }[] = []

function check(name: string, ok: boolean, detail = ''): void {
  results.push({ name, ok, detail })
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}${detail ? ` — ${detail}` : ''}`)
}

async function step(name: string, fn: () => Promise<string | void>): Promise<void> {
  try {
    check(name, true, (await fn()) ?? '')
  } catch (e) {
    check(name, false, e instanceof Error ? e.message : String(e))
  }
}

async function main(): Promise<number> {
  const app = buildDebugBinary()
  if (typeof app === 'number') return app
  const version = readFileSync(join(ROOT, 'VERSION'), 'utf8').trim()

  // withTauriDriver uses a fresh profile, so the first launch really creates the database.
  await withTauriDriver(async () => {
    const key = `cuneva:smoke:${Date.now()}`

    // ------------------------------------------------------------ launch 1
    console.log('\nLaunch 1 (fresh profile)')
    let s = await Session.start(app)
    try {
      await step('UI mounts after storage hydration', async () => {
        await waitForApp(s)
        return await s.sync<string>('return document.title')
      })
      await step('app_info reports VERSION', async () => {
        const info = await s.invoke<{ version: string; os: string }>('app_info')
        if (info.version !== version) throw new Error(`got ${info.version}, VERSION is ${version}`)
        return `${info.version} on ${info.os}`
      })
      await step('a section page shows its "Coming in Phase N" state', async () => {
        await s.sync(`history.pushState({}, '', '/transactions'); window.dispatchEvent(new PopStateEvent('popstate'))`)
        const text = await waitFor('phase notice', () => s.sync<string | null>(`return document.querySelector('[role="status"]')?.textContent ?? null`))
        if (!text.includes('Coming in Phase 5')) throw new Error(`notice says: ${text.trim()}`)
        return text.trim().slice(0, 60)
      })
      await step('settings storage write over IPC', async () => {
        await s.invoke('kv_set', { ns: 'settings', key, value: '{"v":1,"data":"persisted"}' })
      })
      await step('invalid input is rejected', async () => {
        try {
          await s.invoke('kv_set', { ns: 'settings', key: '', value: 'x' })
        } catch (e) {
          return String(e).includes('invalid input') ? 'empty key refused' : `unexpected error: ${String(e)}`
        }
        throw new Error('empty key was accepted')
      })
      await step('removed showcase commands and permissions are refused', async () => {
        const refused: string[] = []
        for (const [cmd, args] of [
          ['notes_list', {}],
          ['kv_load', { ns: 'demo' }],
          ['plugin:clipboard-manager|read_text', {}],
          ['plugin:notification|is_permission_granted', {}],
        ] as const) {
          try {
            await s.invoke(cmd, args)
          } catch {
            refused.push(cmd)
            continue
          }
          throw new Error(`${cmd} was allowed`)
        }
        return `${refused.length} refused`
      })
      await step('system tray created and menu actions work', async () => {
        if (!(await s.invoke<boolean>('tray_available'))) throw new Error('tray not created')
        await s.invoke('tray_menu_action', { id: 'hide' })
        const hidden = !(await s.invoke<boolean>('plugin:window|is_visible', { label: 'main' }))
        await s.invoke('tray_menu_action', { id: 'show' })
        const shown = await s.invoke<boolean>('plugin:window|is_visible', { label: 'main' })
        if (!hidden || !shown) throw new Error(`hide→${hidden ? 'hidden' : 'visible'}, show→${shown ? 'visible' : 'hidden'}`)
        return 'hide and show toggled window visibility'
      })
      await s.screenshot('smoke-native-launch1.png')
    } finally {
      await s.end()
    }

    await sleep(1000)

    // ------------------------------------------------------------ launch 2
    console.log('\nLaunch 2 (same profile)')
    s = await Session.start(app)
    try {
      await waitForApp(s)
      await step('settings data survives restart', async () => {
        const rows = await s.invoke<{ key: string; value: string }[]>('kv_load', { ns: 'settings' })
        if (!rows.some((r) => r.key === key && r.value.includes('persisted'))) throw new Error('key missing')
      })
      await step('UI storage adapter hydrated from SQLite', async () => {
        const rows = await s.invoke<{ key: string }[]>('kv_load', { ns: 'settings' })
        if (!rows.some((r) => r.key === 'cuneva:meta:sqlite-import-v1')) throw new Error('import marker missing: adapter never wrote to SQLite')
        return `${rows.length} settings row(s)`
      })
      await s.screenshot('smoke-native-launch2.png')
    } finally {
      await s.end()
    }
  })

  const failed = results.filter((r) => !r.ok)
  console.log(`\n${results.length - failed.length}/${results.length} checks passed. Screenshots: test-results/smoke-native-launch{1,2}.png`)
  return failed.length ? 1 : 0
}

main().then(
  (code) => process.exit(code),
  (e) => {
    console.error(e)
    process.exit(1)
  },
)
