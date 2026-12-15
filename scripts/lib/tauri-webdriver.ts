/**
 * Shared harness for driving the real Linux debug build through tauri-driver
 * (WebDriver) under Xvfb in the Docker toolchain. Used by `smoke:native` and
 * `a11y:check`.
 */
import { spawn, spawnSync, type ChildProcess } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

// import.meta.dir is set under Bun; tests import this module through Vitest,
// which runs from the repository root.
export const ROOT = import.meta.dir ? resolve(import.meta.dir, '..', '..') : process.cwd()
export const OUT = join(ROOT, 'test-results')
const PORT = 4444
const DRIVER = `http://127.0.0.1:${PORT}`

export type Json = Record<string, unknown>

/** Re-run the calling script under a virtual display and a D-Bus session bus when needed. */
export function ensureDisplay(scriptPath: string): void {
  if (process.env.DISPLAY) return
  const r = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1440x960x24', 'dbus-run-session', '--', 'bun', scriptPath, ...process.argv.slice(2)], { stdio: 'inherit' })
  process.exit(r.status ?? 1)
}

export async function wd(method: string, path: string, body?: Json): Promise<Json> {
  const res = await fetch(`${DRIVER}${path}`, { method, headers: { 'content-type': 'application/json' }, body: body ? JSON.stringify(body) : undefined })
  const json = (await res.json()) as { value: Json }
  if (!res.ok) throw new Error(`${method} ${path}: ${JSON.stringify(json.value)}`)
  return json.value
}

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

export async function waitFor<T>(what: string, fn: () => Promise<T | null | undefined | false>, timeoutMs = 30_000): Promise<T> {
  const end = Date.now() + timeoutMs
  let last: unknown
  while (Date.now() < end) {
    try {
      const v = await fn()
      if (v) return v
    } catch (e) {
      last = e
    }
    await sleep(250)
  }
  throw new Error(`timed out waiting for ${what}${last ? `: ${String(last)}` : ''}`)
}

export class Session {
  constructor(readonly id: string) {}

  static async start(application: string): Promise<Session> {
    const v = await wd('POST', '/session', { capabilities: { alwaysMatch: { browserName: 'wry', 'tauri:options': { application } } } })
    return new Session(v.sessionId as string)
  }

  sync<T>(script: string, ...args: unknown[]): Promise<T> {
    return wd('POST', `/session/${this.id}/execute/sync`, { script, args }) as unknown as Promise<T>
  }

  /** Run a script whose last argument is the completion callback. */
  async(script: string, ...args: unknown[]): Promise<unknown> {
    return wd('POST', `/session/${this.id}/execute/async`, { script, args })
  }

  /** Call a Tauri command from inside the webview. */
  async invoke<T>(cmd: string, args: Json = {}): Promise<T> {
    const r = (await this.async(
      `const done = arguments[arguments.length - 1];
        window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((ok) => done({ ok }), (err) => done({ err: String(err) }))`,
      cmd,
      args,
    )) as { ok?: T; err?: string }
    if (r.err !== undefined) throw new Error(`${cmd}: ${r.err}`)
    return r.ok as T
  }

  async setTimeouts(timeouts: { script?: number; pageLoad?: number; implicit?: number }): Promise<void> {
    await wd('POST', `/session/${this.id}/timeouts`, timeouts)
  }

  async screenshot(name: string): Promise<void> {
    const png = (await wd('GET', `/session/${this.id}/screenshot`)) as unknown as string
    mkdirSync(OUT, { recursive: true })
    writeFileSync(join(OUT, name), Buffer.from(png, 'base64'))
  }

  async end(): Promise<void> {
    await wd('DELETE', `/session/${this.id}`).catch(() => {})
  }
}

/** Wait until the app has mounted (persisted data loaded, layout rendered). */
export async function waitForApp(s: Session): Promise<void> {
  await waitFor('the app to mount', () => s.sync<boolean>(`return !!document.querySelector('#app main, #app nav') && !document.body.innerText.includes('Loading…')`))
}

/** Navigate inside the single-page app without reloading it. */
export async function navigate(s: Session, path: string): Promise<void> {
  await s.sync(`history.pushState({}, '', arguments[0]); window.dispatchEvent(new PopStateEvent('popstate'))`, path)
}

function cargoBinName(): string {
  const toml = readFileSync(join(ROOT, 'src-tauri', 'Cargo.toml'), 'utf8')
  const name = /^\[package\][\s\S]*?^name\s*=\s*"([^"]+)"/m.exec(toml)?.[1]
  if (!name) throw new Error('package name not found in Cargo.toml')
  return name
}

/** Build the debug binary unless `--no-build` was passed. Returns the binary path, or an exit code on failure. */
export function buildDebugBinary(): string | number {
  if (!process.argv.includes('--no-build')) {
    console.log('Building the debug binary (tauri build --debug --no-bundle)…')
    const b = spawnSync('bun', ['run', 'tauri', 'build', '--debug', '--no-bundle'], { cwd: ROOT, stdio: 'inherit' })
    if (b.status !== 0) return b.status ?? 1
  }
  return join(ROOT, 'src-tauri', 'target', 'debug', cargoBinName())
}

/**
 * Start tauri-driver with a fresh, temporary profile (so every run starts from
 * an empty database), run `fn`, then stop the driver and delete the profile.
 */
export async function withTauriDriver<T>(fn: () => Promise<T>): Promise<T> {
  const home = mkdtempSync(join(tmpdir(), 'uitemplate-wd-'))
  const env = {
    ...process.env,
    HOME: home,
    XDG_DATA_HOME: join(home, 'data'),
    XDG_CONFIG_HOME: join(home, 'config'),
    XDG_CACHE_HOME: join(home, 'cache'),
    // Software rendering inside the container.
    WEBKIT_DISABLE_COMPOSITING_MODE: '1',
    LIBGL_ALWAYS_SOFTWARE: '1',
  }
  const driver: ChildProcess = spawn('tauri-driver', ['--port', String(PORT)], { env, stdio: ['ignore', 'inherit', 'inherit'] })
  try {
    await waitFor('tauri-driver', async () => (await fetch(`${DRIVER}/status`)).ok, 15_000)
    return await fn()
  } finally {
    driver.kill()
    rmSync(home, { recursive: true, force: true })
  }
}
