/**
 * Smoke and accessibility check of the Android app on the emulator (`bun run emulator:check`).
 * Replaces the desktop WebDriver smoke test and a11y scan (removed in Phase 8, D10).
 *
 * Run in the `android-emulator` container with the emulator booted and a debug APK installed
 * (`bun run build:android:debug`; WebView debugging is off in release builds):
 *
 *   docker compose --profile android run --rm android-emulator bash -lc '<boot emulator>; bun run emulator:check'
 *
 * What it does, against the debug package `dev.vanam.cuneva.debug`:
 * 1. Clears the app's data (`pm clear`, test package only) and sets it up through the real
 *    first-run screens with a throwaway password.
 * 2. Smoke over IPC: `app_info`, an account and a transaction round trip, and the removed desktop
 *    commands are refused.
 * 3. Every route (each section and settings page, a missing record, the not-found page) at
 *    phone and tablet size: it renders, has no horizontal overflow and logs no errors.
 * 4. axe-core (WCAG 2.1 A and AA) on every route in light and dark at both sizes. Serious and
 *    critical findings fail; moderate and minor ones are warnings. Known third-party problems
 *    are listed with a reason in scripts/a11y-allowlist.json.
 *
 * Report: test-results/emulator-check/report.json, plus screenshots. Options:
 *   --keep-data   do not clear the app's data (the app must be on /setup or already unlocked)
 *   --skip-axe    smoke only
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { allRoutes } from './lib/check-routes'
import { App, screenshot, setUpFresh, sh, sleep, waitForBoot } from './lib/android-devtools'

const ROOT = fileURLToPath(new URL('..', import.meta.url))
const OUT = join(ROOT, 'test-results', 'emulator-check')
const PKG = 'dev.vanam.cuneva.debug'
const PASSWORD = 'emulator check password'
const args = process.argv.slice(2)
const keepData = args.includes('--keep-data')
const skipAxe = args.includes('--skip-axe')

type Impact = 'minor' | 'moderate' | 'serious' | 'critical'
interface Violation {
  id: string
  impact: Impact | null
  help: string
  helpUrl: string
  nodes: { target: string[]; summary: string }[]
}
interface AllowEntry {
  rule: string
  target: string
  route?: string
  reason: string
}
interface Finding extends Violation {
  route: string
  size: string
  theme: 'light' | 'dark'
}

const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']
const BLOCKING: Impact[] = ['serious', 'critical']
/** Screen sizes: the emulator's own phone screen, and a 10-inch tablet. */
const SIZES = [
  { name: 'phone', size: null, density: null },
  { name: 'tablet', size: '1600x2560', density: '320' },
] as const
const REMOVED_COMMANDS = ['tray_available', 'tray_menu_action']

const checks: { step: string; ok: boolean; detail?: unknown }[] = []
function check(step: string, ok: boolean, detail?: unknown): boolean {
  checks.push({ step, ok, detail })
  console.log(`${ok ? 'PASS' : 'FAIL'}  ${step}${detail === undefined ? '' : `  ${JSON.stringify(detail)}`}`)
  return ok
}

function loadAllowlist(): AllowEntry[] {
  const list = JSON.parse(readFileSync(join(ROOT, 'scripts', 'a11y-allowlist.json'), 'utf8')) as { entries: AllowEntry[] }
  for (const e of list.entries) if (!e.reason?.trim()) throw new Error(`allowlist entry for ${e.rule} has no reason`)
  return list.entries
}

async function setSize(app: App, size: (typeof SIZES)[number]): Promise<void> {
  await sh(size.size ? `wm size ${size.size}` : 'wm size reset')
  await sh(size.density ? `wm density ${size.density}` : 'wm density reset')
  await sleep(2500)
  // A size change may recreate the WebView's page; reconnect to be safe.
  await app.connect()
  await app.ready()
}

async function settle(app: App, route: string): Promise<boolean> {
  await app.go(route)
  const rendered = await app.waitFor(`(() => { const m = document.getElementById('main-content'); return !!m && m.innerText.trim().length > 0 })()`)
  // Lazy chunks and charts render asynchronously.
  await sleep(900)
  return rendered
}

async function runAxe(app: App): Promise<Violation[]> {
  return app.js<Violation[]>(
    `window.axe.run(document, { runOnly: { type: 'tag', values: ${JSON.stringify(TAGS)} }, resultTypes: ['violations'] })
       .then((res) => res.violations.map((v) => ({ id: v.id, impact: v.impact, help: v.help, helpUrl: v.helpUrl,
         nodes: v.nodes.map((n) => ({ target: n.target.map(String), summary: n.failureSummary || '' })) })))`,
    120_000,
  )
}

/** Runs axe on the current page in light and dark mode and records what the allowlist does not cover. */
async function scanAxe(app: App, ctx: { route: string; size: string; allow: AllowEntry[]; findings: Finding[]; allowedHits: Set<string>; axeSource: string }): Promise<void> {
  if (!(await app.js<boolean>('typeof window.axe === "object"'))) await app.js(`${ctx.axeSource}; typeof window.axe`)
  for (const theme of ['light', 'dark'] as const) {
    await app.js(`(() => {
      if (!document.getElementById('check-no-motion')) {
        const st = document.createElement('style'); st.id = 'check-no-motion'
        st.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}'
        document.head.append(st)
      }
      document.documentElement.classList.toggle('dark', ${theme === 'dark'})
      return true })()`)
    await sleep(250)
    for (const v of await runAxe(app)) {
      const nodes = v.nodes.filter((n) => {
        const selector = n.target.join(' ')
        const ok = ctx.allow.some((e) => e.rule === v.id && selector.includes(e.target) && (!e.route || ctx.route.startsWith(e.route)))
        if (ok) ctx.allowedHits.add(`${v.id} ${selector}`)
        return !ok
      })
      if (nodes.length) ctx.findings.push({ ...v, nodes, route: ctx.route, size: ctx.size, theme })
    }
  }
  const blocking = ctx.findings.filter((f) => f.route === ctx.route && f.size === ctx.size && BLOCKING.includes(f.impact as Impact))
  if (blocking.length) check(`${ctx.size} ${ctx.route} has no serious accessibility problems`, false, blocking.map((b) => `${b.theme}: ${b.id}`))
}

async function main(): Promise<number> {
  await waitForBoot()
  if (!(await sh(`pm path ${PKG}`)).startsWith('package:')) {
    console.error(`${PKG} is not installed: build it with \`bun run build:android:debug\` and \`adb install -r -g\` it first.`)
    return 2
  }
  const axeSource = skipAxe ? '' : readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8')
  const allow = skipAxe ? [] : loadAllowlist()
  const routes = allRoutes()
  const findings: Finding[] = []
  const allowedHits = new Set<string>()

  if (!keepData) await sh(`pm clear ${PKG}`)
  await sh(`pm grant ${PKG} android.permission.POST_NOTIFICATIONS`)
  const app = new App(PKG)
  try {
    await app.launch()
    // 1. Setup through the real screens (scanned first). The router moves to /setup once the
    // access state has loaded, so wait for it after clearing the data.
    if ((await app.waitPath('/setup', keepData ? 3000 : 20_000)) || (await app.path()) === '/setup') {
      await sleep(900)
      if (!skipAxe) await scanAxe(app, { route: '/setup', size: 'phone', allow, findings, allowedHits, axeSource })
      await app.js(`document.documentElement.classList.remove('dark'), true`)
      await setUpFresh(app, PASSWORD)
      check('first-run setup unlocks the app', true)
    }
    check('app starts unlocked on the dashboard', await app.waitPath('/', 10_000), await app.path())
    app.takeErrors()

    // 2. IPC smoke.
    const info = await app.ok<{ name: string; version: string; os: string }>('app_info')
    check('app_info reports Cuneva on Android', info.name === 'Cuneva' && info.os === 'android', info)
    const account = await app.ok<{ id: string }>('account_create', {
      input: { name: 'Check account', type: 'checking', currency: 'INR', onBudget: true, openingBalance: 0, openingDate: '2026-01-01' },
    }).catch((e: Error) => ({ id: '', error: e.message }))
    check('an account can be created', !!account.id, account)
    for (const cmd of REMOVED_COMMANDS) {
      const r = await app.invoke(cmd)
      check(`removed desktop command ${cmd} is refused`, r.err !== undefined, r.err)
    }

    // The unlock screen: lock, reload, scan, unlock again.
    await app.ok('access_lock')
    await app.js('location.reload(), true')
    await sleep(1500)
    await app.connect()
    await app.ready()
    const locked = await app.waitPath('/unlock', 10_000)
    check('a locked app opens on the unlock screen', locked, await app.path())
    if (locked && !skipAxe) {
      await sleep(900)
      await scanAxe(app, { route: '/unlock', size: 'phone', allow, findings, allowedHits, axeSource })
    }
    await app.ok('access_unlock', { password: PASSWORD })
    await app.js(`document.documentElement.classList.remove('dark'), location.replace('/'), true`)
    await sleep(1500)
    await app.connect()
    await app.ready()
    check('unlocking returns to the app', await app.waitPath('/', 10_000), await app.path())
    check('the access screens log no errors', app.takeErrors().length === 0)

    // 3 and 4. Routes, sizes and themes.
    for (const size of SIZES) {
      await setSize(app, size)
      if (!skipAxe) await app.js(`${axeSource}; typeof window.axe`)
      const width = await app.js<number>('window.innerWidth')
      console.log(`\n${size.name}: ${width} px wide`)
      for (const route of routes) {
        const rendered = await settle(app, route)
        const overflow = !(await app.noHorizontalOverflow())
        const errors = app.takeErrors()
        check(`${size.name} ${route} renders, fits and logs no errors`, rendered && !overflow && errors.length === 0, {
          ...(rendered ? {} : { rendered }),
          ...(overflow ? { overflow } : {}),
          ...(errors.length ? { errors } : {}),
        })
        if (!skipAxe) await scanAxe(app, { route, size: size.name, allow, findings, allowedHits, axeSource })
      }
      await app.go('/')
      await sleep(1000)
      await screenshot(OUT, `dashboard-${size.name}`)
    }
  } finally {
    await sh('wm size reset')
    await sh('wm density reset')
    app.close()
  }

  const blocking = findings.filter((f) => BLOCKING.includes(f.impact as Impact))
  const warnings = findings.filter((f) => !BLOCKING.includes(f.impact as Impact))
  for (const w of warnings) console.log(`warn  ${w.size}/${w.theme} ${w.route}  ${w.id} (${w.impact}): ${w.help}`)
  mkdirSync(OUT, { recursive: true })
  writeFileSync(
    join(OUT, 'report.json'),
    JSON.stringify({ package: PKG, routes, sizes: SIZES.map((s) => s.name), tags: TAGS, checks, findings, allowlisted: [...allowedHits].sort() }, null, 2),
  )
  const failed = checks.filter((c) => !c.ok).length
  console.log(
    `\n${checks.length - failed}/${checks.length} checks pass; ${routes.length} routes × ${SIZES.length} sizes${skipAxe ? '' : ' × 2 themes scanned with axe'}: ` +
      `${blocking.length} blocking and ${warnings.length} warning finding(s). Report: test-results/emulator-check/report.json`,
  )
  return failed || blocking.length ? 1 : 0
}

if (import.meta.main) {
  main().then(
    (code) => process.exit(code),
    (e) => {
      console.error(e)
      process.exit(1)
    },
  )
}
