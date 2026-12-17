/**
 * Automated accessibility scan of the real Linux debug build (Docker toolchain):
 *
 *   docker compose run --rm dev bun run a11y:check            # builds a debug binary first
 *   docker compose run --rm dev bun run a11y:check --no-build
 *
 * Launches the app through tauri-driver under Xvfb, injects axe-core into the
 * real WebKitGTK webview and checks every route against WCAG 2.1 A and AA, at
 * 1440 px (desktop layout) and 375 px (mobile layout), in light and dark mode.
 *
 * Serious and critical violations fail the run. Moderate and minor ones are
 * reported as warnings. Known third-party problems that cannot be fixed here are
 * listed, each with a reason, in scripts/a11y-allowlist.json.
 * The full report goes to test-results/a11y-report.json.
 *
 * An automated scan finds only part of all accessibility problems. Keyboard,
 * focus and screen-reader checks stay manual (see CONTRIBUTING.md).
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { NAV_SECTIONS } from '../src/config/navigation'
import { buildDebugBinary, ensureDisplay, navigate, OUT, ROOT, Session, sleep, waitFor, waitForApp, withTauriDriver } from './lib/tauri-webdriver'

type Impact = 'minor' | 'moderate' | 'serious' | 'critical'
interface Node {
  target: string[]
  summary: string
}
interface Violation {
  id: string
  impact: Impact | null
  help: string
  helpUrl: string
  nodes: Node[]
}
interface AllowEntry {
  rule: string
  /** Substring of the failing element's CSS selector. */
  target: string
  /** Optional route prefix; the entry applies to every route when omitted. */
  route?: string
  reason: string
}
interface Finding extends Violation {
  route: string
  viewport: string
  theme: 'light' | 'dark'
}

const VIEWPORTS = [
  { name: 'desktop', width: 1440, height: 900 },
  { name: 'mobile', width: 375, height: 812 },
]
const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']
/** Sections with a `/<section>/:id` record page (src/router/pages.ts `detail`). */
export const DETAIL_SECTIONS = ['accounts']
/** A well-formed id no record has. */
export const MISSING_RECORD = '00000000-0000-7000-8000-000000000000'
const BLOCKING: Impact[] = ['serious', 'critical']

/**
 * Every route of the app: each section and child page, one record page per section that has
 * them (the browser preview has no records, so it shows its not-found state), the setup and
 * unlock screens, and the not-found page.
 */
export function allRoutes(): string[] {
  const routes: string[] = []
  for (const s of NAV_SECTIONS) {
    if (s.id !== 'settings') routes.push(s.path)
    for (const c of s.children ?? []) routes.push(`${s.path === '/' ? '' : s.path}/${c.slug}`)
    if (DETAIL_SECTIONS.includes(s.id)) routes.push(`${s.path}/${MISSING_RECORD}`)
  }
  routes.push('/setup', '/unlock', '/this-page-does-not-exist')
  return routes
}

function loadAllowlist(): AllowEntry[] {
  const list = JSON.parse(readFileSync(join(ROOT, 'scripts', 'a11y-allowlist.json'), 'utf8')) as { entries: AllowEntry[] }
  for (const e of list.entries) if (!e.reason?.trim()) throw new Error(`allowlist entry for ${e.rule} has no reason`)
  return list.entries
}

function allowed(entries: AllowEntry[], rule: string, route: string, target: string[]): boolean {
  const selector = target.join(' ')
  return entries.some((e) => e.rule === rule && selector.includes(e.target) && (!e.route || route.startsWith(e.route)))
}

async function setViewport(s: Session, width: number, height: number): Promise<void> {
  // Resize the app window through the window plugin (the same API the Native
  // Playground uses), then wait for the layout to follow.
  await s.invoke('plugin:window|set_size', { label: 'main', value: { Logical: { width, height } } })
  await waitFor(`a ${width} px viewport`, () => s.sync<boolean>('return Math.abs(window.innerWidth - arguments[0]) <= 2', width), 10_000)
  await sleep(400)
}

async function settle(s: Session, route: string): Promise<void> {
  await navigate(s, route)
  await waitFor(`${route} to render`, () => s.sync<boolean>(`const m = document.getElementById('main-content'); return !!m && m.innerText.trim().length > 0`), 15_000)
  // Lazy chunks, charts and maps render asynchronously.
  await sleep(900)
}

async function runAxe(s: Session): Promise<Violation[]> {
  const r = (await s.async(
    `const done = arguments[arguments.length - 1];
     window.axe.run(document, { runOnly: { type: 'tag', values: arguments[0] }, resultTypes: ['violations'] })
       .then((res) => done({ ok: res.violations.map((v) => ({ id: v.id, impact: v.impact, help: v.help, helpUrl: v.helpUrl,
         nodes: v.nodes.map((n) => ({ target: n.target.map(String), summary: n.failureSummary || '' })) })) }),
         (err) => done({ err: String(err) }))`,
    TAGS,
  )) as { ok?: Violation[]; err?: string }
  if (r.err !== undefined) throw new Error(`axe.run: ${r.err}`)
  return r.ok ?? []
}

async function main(): Promise<number> {
  const app = buildDebugBinary()
  if (typeof app === 'number') return app
  const axeSource = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8')
  const allow = loadAllowlist()
  const routes = allRoutes()
  const findings: Finding[] = []
  const allowedHits = new Set<string>()

  await withTauriDriver(async () => {
    const s = await Session.start(app)
    try {
      await s.setTimeouts({ script: 120_000 })
      await waitForApp(s)
      await s.sync(`${axeSource}\nreturn typeof window.axe`)
      if ((await s.sync<string>('return typeof window.axe')) !== 'object') throw new Error('axe-core did not load in the webview')

      for (const vp of VIEWPORTS) {
        await setViewport(s, vp.width, vp.height)
        for (const route of routes) {
          await settle(s, route)
          for (const theme of ['light', 'dark'] as const) {
            // Switch transitions and animations off entirely, so colours are measured in their
            // final state. (Headless WebKit does not advance transitions, so even the app's
            // 0.01 ms reduce-motion transitions would freeze colours mid-way.)
            await s.sync(
              `const h = document.documentElement
               if (!document.getElementById('a11y-no-motion')) {
                 const st = document.createElement('style'); st.id = 'a11y-no-motion'
                 st.textContent = '*,*::before,*::after{transition:none!important;animation:none!important}'
                 document.head.append(st)
               }
               h.classList.toggle('dark', arguments[0])`,
              theme === 'dark',
            )
            await sleep(250)
            for (const v of await runAxe(s)) {
              const nodes = v.nodes.filter((n) => {
                const ok = allowed(allow, v.id, route, n.target)
                if (ok) allowedHits.add(`${v.id} ${n.target.join(' ')}`)
                return !ok
              })
              if (nodes.length) findings.push({ ...v, nodes, route, viewport: vp.name, theme })
            }
          }
          const blocking = findings.filter((f) => f.route === route && f.viewport === vp.name && BLOCKING.includes(f.impact as Impact))
          console.log(`${blocking.length ? 'FAIL' : 'ok  '}  ${vp.name.padEnd(7)} ${route}${blocking.length ? `  (${blocking.map((b) => b.id).join(', ')})` : ''}`)
        }
        await s.screenshot(`a11y-${vp.name}.png`)
      }
      // Leave the window at its default size.
      await setViewport(s, 1280, 820)
    } finally {
      await s.end()
    }
  })

  mkdirSync(OUT, { recursive: true })
  writeFileSync(join(OUT, 'a11y-report.json'), JSON.stringify({ tags: TAGS, routes, findings, allowlisted: [...allowedHits].sort() }, null, 2))

  const blocking = findings.filter((f) => BLOCKING.includes(f.impact as Impact))
  const warnings = findings.length - blocking.length
  const summarize = (list: Finding[]) => {
    const byRule = new Map<string, Finding[]>()
    for (const f of list) byRule.set(f.id, [...(byRule.get(f.id) ?? []), f])
    for (const [id, fs] of byRule) {
      console.log(`\n  ${id} (${fs[0]!.impact}): ${fs[0]!.help}  ${fs[0]!.helpUrl}`)
      const seen = new Set<string>()
      for (const f of fs)
        for (const n of f.nodes) {
          const key = `${f.route} ${n.target.join(' ')}`
          if (seen.has(key) || seen.size >= 12) continue
          seen.add(key)
          console.log(`    ${f.viewport}/${f.theme} ${f.route}  ${n.target.join(' ')}`)
        }
    }
  }
  if (blocking.length) {
    console.log(`\nBlocking (serious/critical):`)
    summarize(blocking)
  }
  if (warnings) {
    console.log(`\nWarnings (moderate/minor):`)
    summarize(findings.filter((f) => !BLOCKING.includes(f.impact as Impact)))
  }
  console.log(
    `\n${routes.length} routes × ${VIEWPORTS.length} viewports × 2 themes scanned. ${blocking.length} blocking and ${warnings} warning result(s); ${allowedHits.size} allowlisted element(s). Report: test-results/a11y-report.json`,
  )
  return blocking.length ? 1 : 0
}

if (import.meta.main) {
  ensureDisplay(import.meta.path)
  main().then(
    (code) => process.exit(code),
    (e) => {
      console.error(e)
      process.exit(1)
    },
  )
}
