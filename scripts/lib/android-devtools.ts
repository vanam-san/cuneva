/**
 * Drive the Cuneva app on an Android emulator or phone from a script: adb for the device and
 * Chrome DevTools (over `adb forward`) for the app's WebView. Debug builds only: release builds
 * do not allow WebView debugging.
 *
 * Used by `bun run emulator:check` (scripts/emulator-check.ts), which runs in the
 * `android-emulator` container (`docker compose --profile android run --rm android-emulator …`).
 */
import { $ } from 'bun'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

export const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

type CdpMessage = { id?: number; method?: string; params?: Record<string, unknown>; result?: Record<string, unknown> }
type EvalReply = { result?: { exceptionDetails?: unknown; result?: { value?: unknown } } }

/** adb shell, trimmed output, never throws. */
export async function sh(cmd: string): Promise<string> {
  return (await $`adb shell ${{ raw: cmd }}`.nothrow().text()).trim()
}

export async function waitForBoot(timeoutMs = 300_000): Promise<void> {
  await $`adb wait-for-device`.quiet()
  const end = Date.now() + timeoutMs
  while (Date.now() < end) {
    if ((await sh('getprop sys.boot_completed')) === '1') return
    await sleep(2000)
  }
  throw new Error('the device did not finish booting')
}

export async function screenshot(dir: string, name: string): Promise<void> {
  mkdirSync(dir, { recursive: true })
  const png = await $`adb exec-out screencap -p`.arrayBuffer()
  writeFileSync(join(dir, `${name}.png`), new Uint8Array(png))
}

/** One WebView page of `pkg`, reached through DevTools. */
export class App {
  private ws: WebSocket | null = null
  private seq = 0
  private pending = new Map<number, (m: CdpMessage) => void>()
  /** Uncaught exceptions and console errors since the last {@link takeErrors}. */
  private errors: string[] = []

  constructor(readonly pkg: string) {}

  async launch(): Promise<void> {
    await $`adb shell monkey -p ${this.pkg} -c android.intent.category.LAUNCHER 1`.quiet()
    await sleep(1500)
    await this.connect()
    await this.ready()
  }

  async connect(): Promise<void> {
    this.ws?.close()
    for (let i = 0; i < 60; i++) {
      const pid = await sh(`pidof ${this.pkg}`)
      if (pid) {
        await $`adb forward --remove-all`.nothrow().quiet()
        await $`adb forward tcp:9222 localabstract:webview_devtools_remote_${pid}`.nothrow().quiet()
        try {
          const pages = (await (await fetch('http://127.0.0.1:9222/json')).json()) as { type: string; webSocketDebuggerUrl: string }[]
          const page = pages.find((p) => p.type === 'page')
          if (page) {
            const ws = new WebSocket(page.webSocketDebuggerUrl)
            await new Promise((res, rej) => {
              ws.onopen = res
              ws.onerror = rej
            })
            ws.onmessage = (m) => this.onMessage(JSON.parse(String(m.data)) as CdpMessage)
            this.ws = ws
            await this.send('Runtime.enable')
            return
          }
        } catch {
          /* not ready yet */
        }
      }
      await sleep(1000)
    }
    throw new Error(`no DevTools page for ${this.pkg} (is it a debug build?)`)
  }

  private onMessage(msg: CdpMessage): void {
    if (msg.id && this.pending.has(msg.id)) {
      this.pending.get(msg.id)!(msg)
      this.pending.delete(msg.id)
      return
    }
    if (msg.method === 'Runtime.exceptionThrown') {
      const d = msg.params?.exceptionDetails as { exception?: { description?: string }; text?: string; url?: string; lineNumber?: number } | undefined
      const where = d?.url ? ` (${d.url}:${(d.lineNumber ?? 0) + 1})` : ''
      this.errors.push(`exception: ${d?.exception?.description ?? d?.text ?? 'unknown'}${where}`)
    } else if (msg.method === 'Runtime.consoleAPICalled' && msg.params?.type === 'error') {
      const args = (msg.params.args as { value?: unknown; description?: string }[] | undefined) ?? []
      this.errors.push(`console.error: ${args.map((a) => a.description ?? String(a.value)).join(' ')}`)
    }
  }

  takeErrors(): string[] {
    const out = this.errors
    this.errors = []
    return out
  }

  send(method: string, params: Record<string, unknown> = {}, timeoutMs = 60_000): Promise<CdpMessage> {
    const id = ++this.seq
    return new Promise((res, rej) => {
      this.pending.set(id, res)
      setTimeout(() => rej(new Error(`DevTools timeout: ${method}`)), timeoutMs)
      this.ws!.send(JSON.stringify({ id, method, params }))
    })
  }

  /** Evaluate `expression` in the page (promises are awaited) and return its JSON value. */
  async js<T = unknown>(expression: string, timeoutMs = 60_000): Promise<T> {
    const reply = (await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, timeoutMs)) as EvalReply
    if (reply.result?.exceptionDetails) throw new Error(JSON.stringify(reply.result.exceptionDetails))
    return reply.result?.result?.value as T
  }

  async ready(timeoutMs = 30_000): Promise<void> {
    const end = Date.now() + timeoutMs
    while (Date.now() < end) {
      const ok = await this.js<boolean>(`typeof window.__TAURI_INTERNALS__?.invoke === 'function' && !!document.querySelector('#app > *')`).catch(() => false)
      if (ok) return
      await sleep(250)
    }
    throw new Error('the app did not become ready')
  }

  /** Call a Tauri command; resolves `{ ok }` or `{ err }` and never throws. */
  async invoke<T = unknown>(cmd: string, args: object = {}): Promise<{ ok?: T; err?: string }> {
    const r = await this.js<string>(
      `window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)}).then((v) => 'ok:' + JSON.stringify(v ?? null), (e) => 'err:' + String(e))`,
    )
    return r.startsWith('ok:') ? { ok: JSON.parse(r.slice(3)) as T } : { err: r.slice(4) }
  }

  async ok<T = unknown>(cmd: string, args: object = {}): Promise<T> {
    const r = await this.invoke<T>(cmd, args)
    if (r.err !== undefined) throw new Error(`${cmd}: ${r.err}`)
    return r.ok as T
  }

  path(): Promise<string> {
    return this.js<string>('location.pathname')
  }

  async waitPath(p: string, timeoutMs = 20_000): Promise<boolean> {
    const end = Date.now() + timeoutMs
    while (Date.now() < end) {
      if ((await this.path().catch(() => '')) === p) return true
      await sleep(250)
    }
    return false
  }

  async waitFor(expression: string, timeoutMs = 15_000): Promise<boolean> {
    const end = Date.now() + timeoutMs
    while (Date.now() < end) {
      if (await this.js<boolean>(expression).catch(() => false)) return true
      await sleep(250)
    }
    return false
  }

  /** Client-side navigation through the router (no reload). */
  go(to: string): Promise<unknown> {
    return this.js(`history.pushState({}, '', ${JSON.stringify(to)}), dispatchEvent(new PopStateEvent('popstate')), true`)
  }

  async fill(selector: string, value: string): Promise<void> {
    if (!(await this.waitFor(`!!document.querySelector(${JSON.stringify(selector)})`))) throw new Error(`no ${selector}`)
    await this.js(
      `(() => { const el = document.querySelector(${JSON.stringify(selector)}); el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', { bubbles: true })); return true })()`,
    )
  }

  /** Click the first button whose text includes `text`, without waiting for what it opens. */
  clickText(text: string): Promise<boolean> {
    return this.js<boolean>(
      `(() => { const b = [...document.querySelectorAll('button')].find((x) => x.innerText.includes(${JSON.stringify(text)})); if (b) setTimeout(() => b.click(), 0); return !!b })()`,
    )
  }

  bodyHas(text: string): Promise<boolean> {
    return this.js<boolean>(`document.body.innerText.includes(${JSON.stringify(text)})`).catch(() => false)
  }

  noHorizontalOverflow(): Promise<boolean> {
    return this.js<boolean>('document.documentElement.scrollWidth <= window.innerWidth + 1')
  }

  close(): void {
    this.ws?.close()
  }
}

/**
 * First-run setup through the real screens ("Start fresh", base currency, admin password),
 * then a long auto-lock so the check is not interrupted. Expects the app on /setup.
 */
export async function setUpFresh(app: App, password: string): Promise<void> {
  await app.waitFor(`document.body.innerText.includes('Start fresh')`)
  await sleep(800)
  for (let i = 0; i < 5 && !(await app.bodyHas('Base currency')); i++) {
    await app.clickText('Start fresh')
    await app.waitFor(`document.body.innerText.includes('Base currency')`, 5000)
  }
  await sleep(500)
  for (let i = 0; i < 5 && !(await app.js<boolean>("!!document.querySelector('#new-password')")); i++) {
    await app.clickText('Next')
    await sleep(1500)
  }
  await app.fill('#new-password', password)
  await app.fill('#confirm-password', password)
  await app.js(`(() => { document.querySelector('form').requestSubmit(); return true })()`)
  if (!(await app.waitPath('/', 30_000))) throw new Error('setup did not unlock the app')
  await app.ok('access_set_auto_lock', { autoLock: { idleMinutes: 60, lockOnBackground: false, backgroundGraceSeconds: 300 } })
}
