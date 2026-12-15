/* eslint-disable vue/one-component-per-file -- small inline test components */
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type App, defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter, type Router, RouterView } from 'vue-router'

const toastError = vi.hoisted(() => vi.fn())
const logMock = vi.hoisted(() => vi.fn(async () => {}))
vi.mock('vue-sonner', () => ({ toast: { error: toastError } }))
vi.mock('@/services/native', () => ({ log: logMock }))

const { installErrorHandlers, isChunkLoadError, isRenderError, reloadOnceForChunkError, reportError } = await import('@/services/errors')
const { renderStartupError } = await import('@/lib/startupError')
const ErrorBoundary = (await import('@/components/shared/ErrorBoundary.vue')).default
const SkipLink = (await import('@/components/layout/SkipLink.vue')).default
const { buildRoutes } = await import('@/router/routes')
const { allRoutes } = await import('../../scripts/a11y-check')

beforeEach(() => {
  toastError.mockClear()
  logMock.mockClear()
  vi.useFakeTimers({ toFake: ['Date'] })
  // Move past the toast de-duplication window between tests.
  vi.setSystemTime(Date.now() + 60_000)
})
afterEach(() => {
  vi.useRealTimers()
  document.body.innerHTML = ''
})

class MemoryStorage {
  data = new Map<string, string>()
  getItem(k: string) {
    return this.data.get(k) ?? null
  }
  setItem(k: string, v: string) {
    this.data.set(k, v)
  }
}

describe('chunk load errors', () => {
  it.each([
    'Failed to fetch dynamically imported module: http://localhost/assets/Page-abc.js',
    'Importing a module script failed.',
    'error loading dynamically imported module',
    'Unable to preload CSS for /assets/x.css',
  ])('recognises "%s"', (message) => {
    expect(isChunkLoadError(new TypeError(message))).toBe(true)
  })

  it('does not treat ordinary errors as chunk errors', () => {
    expect(isChunkLoadError(new Error('Cannot read properties of undefined'))).toBe(false)
    expect(isChunkLoadError('network down')).toBe(false)
  })

  it('reloads at most once per app version', () => {
    const storage = new MemoryStorage()
    const reload = vi.fn()
    expect(reloadOnceForChunkError(reload, '1.0.0', storage)).toBe(true)
    expect(reloadOnceForChunkError(reload, '1.0.0', storage)).toBe(false)
    expect(reload).toHaveBeenCalledTimes(1)
    // A new version may reload once again.
    expect(reloadOnceForChunkError(reload, '1.0.1', storage)).toBe(true)
    expect(reload).toHaveBeenCalledTimes(2)
  })

  it('does not reload when session storage is unavailable', () => {
    const reload = vi.fn()
    const broken = {
      getItem: () => {
        throw new Error('denied')
      },
      setItem: () => {},
    }
    expect(reloadOnceForChunkError(reload, '1.0.0', broken)).toBe(false)
    expect(reload).not.toHaveBeenCalled()
  })
})

describe('isRenderError', () => {
  it.each(['setup function', 'render function', 'mounted hook', 'https://vuejs.org/error-reference/#runtime-0', 'https://vuejs.org/error-reference/#runtime-1', 'https://vuejs.org/error-reference/#runtime-m'])(
    'treats %s as a render failure',
    (info) => expect(isRenderError(info)).toBe(true),
  )

  it.each(['component event handler', 'native event handler', 'watcher callback', 'https://vuejs.org/error-reference/#runtime-5', 'https://vuejs.org/error-reference/#runtime-6', 'https://vuejs.org/error-reference/#runtime-3'])(
    'leaves %s to the global handler',
    (info) => expect(isRenderError(info)).toBe(false),
  )
})

describe('reportError', () => {
  it('logs the error and shows a toast', () => {
    reportError(new Error('boom'), 'Testing')
    expect(logMock).toHaveBeenCalledWith('error', expect.stringContaining('Testing: boom'))
    expect(toastError).toHaveBeenCalledWith('Something went wrong', { description: 'boom' })
  })

  it('merges identical toasts within two seconds but always logs', () => {
    reportError(new Error('same'), 'a')
    reportError(new Error('same'), 'b')
    expect(toastError).toHaveBeenCalledTimes(1)
    expect(logMock).toHaveBeenCalledTimes(2)
    vi.setSystemTime(Date.now() + 2500)
    reportError(new Error('same'), 'c')
    expect(toastError).toHaveBeenCalledTimes(2)
  })
})

describe('installErrorHandlers', () => {
  function setup(mounted: boolean) {
    const app = { config: {} } as unknown as App
    let routerHandler: ((err: unknown, to: { fullPath: string }) => void) | undefined
    const router = {
      onError: (fn: typeof routerHandler) => (routerHandler = fn),
      resolve: () => ({ href: '/x' }),
    } as unknown as Router
    const target = new EventTarget() as unknown as Window
    const onStartupError = vi.fn()
    installErrorHandlers(app, router, { target, isMounted: () => mounted, onStartupError })
    return { app, target, onStartupError, routerError: (e: unknown) => routerHandler!(e, { fullPath: '/charts/line' }) }
  }

  it('sends errors before mount to the startup screen instead of a toast', () => {
    const { app, onStartupError } = setup(false)
    const err = new Error('store failed')
    app.config.errorHandler!(err, null, 'setup function')
    expect(onStartupError).toHaveBeenCalledWith(err)
    expect(toastError).not.toHaveBeenCalled()
  })

  it('reports Vue errors after mount', () => {
    const { app, onStartupError } = setup(true)
    app.config.errorHandler!(new Error('click failed'), null, 'component event handler')
    expect(onStartupError).not.toHaveBeenCalled()
    expect(toastError).toHaveBeenCalledWith('Something went wrong', { description: 'click failed' })
  })

  it('reports unhandled promise rejections', () => {
    const { target } = setup(true)
    const event = Object.assign(new Event('unhandledrejection'), { reason: new Error('async failed') })
    target.dispatchEvent(event)
    expect(toastError).toHaveBeenCalledWith('Something went wrong', { description: 'async failed' })
    expect(logMock).toHaveBeenCalledWith('error', expect.stringContaining('Unhandled promise rejection: async failed'))
  })

  it('reports uncaught errors but ignores error events without an Error', () => {
    const { target } = setup(true)
    target.dispatchEvent(Object.assign(new Event('error'), { error: null, message: 'ResizeObserver loop limit exceeded' }))
    expect(toastError).not.toHaveBeenCalled()
    target.dispatchEvent(Object.assign(new Event('error'), { error: new Error('outside Vue') }))
    expect(toastError).toHaveBeenCalledWith('Something went wrong', { description: 'outside Vue' })
  })

  it('reports navigation errors that are not chunk errors', () => {
    const { routerError } = setup(true)
    routerError(new Error('guard failed'))
    expect(logMock).toHaveBeenCalledWith('error', expect.stringContaining('Opening /charts/line failed: guard failed'))
  })

  it('reports a chunk error instead of reloading when this version already reloaded', () => {
    sessionStorage.setItem('uitemplate:chunk-reload', __APP_VERSION__)
    const { routerError, target } = setup(true)
    routerError(new TypeError('Failed to fetch dynamically imported module: /assets/Page.js'))
    expect(toastError).toHaveBeenCalledTimes(1)
    const preload = new Event('vite:preloadError', { cancelable: true })
    target.dispatchEvent(preload)
    expect(preload.defaultPrevented).toBe(false)
    sessionStorage.clear()
  })
})

describe('startup error screen', () => {
  it('shows the message as text with a working Reload button', () => {
    const root = document.createElement('div')
    root.innerHTML = '<p>Loading…</p>'
    document.body.append(root)
    const reload = vi.fn()
    renderStartupError(root, new Error('<img src=x onerror="alert(1)"> broke'), reload)

    const alert = root.querySelector('[role="alert"]')!
    expect(alert.textContent).toContain('The app could not start')
    expect(alert.textContent).toContain('<img src=x onerror="alert(1)"> broke')
    expect(root.querySelector('img')).toBeNull()
    expect(root.textContent).not.toContain('Loading…')

    const button = root.querySelector('button')!
    expect(document.activeElement).toBe(button)
    button.click()
    expect(reload).toHaveBeenCalledOnce()
  })
})

describe('ErrorBoundary', () => {
  const Broken = defineComponent({
    setup() {
      throw new Error('page setup failed')
    },
    render: () => null,
  })
  const ClickFails = defineComponent({
    setup: () => () =>
      h('button', {
        onClick: () => {
          throw new Error('click failed')
        },
      }, 'Do it'),
  })
  const Fine = defineComponent({ setup: () => () => h('p', 'Fine page') })

  async function mountWithRouter() {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/', component: Fine },
        { path: '/broken', component: Broken },
        { path: '/click', component: ClickFails },
        { path: '/fine', component: Fine },
      ],
    })
    const Shell = defineComponent({ setup: () => () => h(ErrorBoundary, null, { default: () => h(RouterView) }) })
    const wrapper = mount(Shell, { global: { plugins: [router] } })
    return { wrapper, router }
  }

  it('replaces a page that fails to render with an error card, and clears it on navigation', async () => {
    const { wrapper, router } = await mountWithRouter()
    await router.push('/broken')
    await flushPromises()
    expect(wrapper.find('[data-testid="load-error"]').exists()).toBe(true)
    expect(wrapper.text()).toContain('page setup failed')
    expect(toastError).toHaveBeenCalledOnce()

    await router.push('/fine')
    await flushPromises()
    expect(wrapper.find('[data-testid="load-error"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('Fine page')
  })

  it('remounts the page when "Try again" is pressed', async () => {
    const { wrapper, router } = await mountWithRouter()
    await router.push('/broken')
    await flushPromises()
    const retry = wrapper.findAll('button').find((b) => b.text().includes('Try again'))!
    await retry.trigger('click')
    await flushPromises()
    // The page fails again, so the card is back, and a second report was made.
    expect(wrapper.find('[data-testid="load-error"]').exists()).toBe(true)
    expect(logMock).toHaveBeenCalledTimes(2)
  })

  it('keeps the page when only an event handler throws', async () => {
    const { wrapper, router } = await mountWithRouter()
    await router.push('/click')
    await flushPromises()
    const errors: unknown[] = []
    wrapper.vm.$.appContext.config.errorHandler = (e) => void errors.push(e)
    await wrapper.find('button').trigger('click')
    expect(wrapper.find('[data-testid="load-error"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('Do it')
    expect(errors).toHaveLength(1)
  })
})

describe('skip link', () => {
  it('moves focus to the main content without changing the route', async () => {
    const main = document.createElement('main')
    main.id = 'main-content'
    main.tabIndex = -1
    document.body.append(main)
    const wrapper = mount(SkipLink, { attachTo: document.body })
    const link = wrapper.get('a')
    expect(link.text()).toBe('Skip to content')
    expect(link.classes()).toContain('sr-only')
    expect(link.classes()).toContain('focus:not-sr-only')
    const before = location.href
    await link.trigger('click')
    expect(document.activeElement).toBe(main)
    expect(location.href).toBe(before)
    wrapper.unmount()
  })

  it('is the first element of both layouts', () => {
    for (const file of ['DesktopLayout.vue', 'MobileLayout.vue']) {
      const template = readFileSync(join('src', 'layouts', file), 'utf8').split('<template>')[1]!
      const firstTag = /<([A-Za-z]+)/g
      const tags = [...template.matchAll(firstTag)].map((m) => m[1])
      // Desktop: SkipLink first. Mobile: inside the root wrapper, before the top bar.
      expect(tags.slice(0, 2)).toContain('SkipLink')
      expect(template).toContain('<ErrorBoundary>')
    }
  })
})

describe('accessible names (static check)', () => {
  function vueFiles(dir: string): string[] {
    return readdirSync(dir).flatMap((name) => {
      const p = join(dir, name)
      if (statSync(p).isDirectory()) return name === 'ui' ? [] : vueFiles(p)
      return p.endsWith('.vue') ? [p] : []
    })
  }

  // An opening <Button …> tag, allowing quoted attribute values that contain ">".
  const openTag = /<Button\b(?:[^>"']|"[^"]*"|'[^']*')*>/g

  it('every icon-only button has an aria-label or screen-reader text', () => {
    const missing: string[] = []
    let checked = 0
    for (const file of vueFiles('src')) {
      const source = readFileSync(file, 'utf8')
      for (const m of source.matchAll(openTag)) {
        const tag = m[0]
        if (!/\bsize="icon/.test(tag)) continue
        checked++
        if (/\s:?aria-label=/.test(tag)) continue
        const body = source.slice(m.index! + tag.length, source.indexOf('</Button>', m.index!))
        if (/sr-only/.test(body)) continue
        missing.push(`${file}:${source.slice(0, m.index).split('\n').length}`)
      }
    }
    expect(checked).toBeGreaterThan(20)
    expect(missing).toEqual([])
  })

  it('every step of the wizard stepper has a name, including completed steps', () => {
    const source = readFileSync('src/pages/components/FormControlsShowcase.vue', 'utf8')
    expect(source).toMatch(/:aria-label="`Step \$\{s\.step\}: \$\{s\.title\}\$\{state === 'completed' \? ' \(completed\)' : ''\}`"/)
  })
})

describe('colour tokens meet WCAG AA (4.5:1)', () => {
  type Oklch = [number, number, number]
  const toLab = ([L, c, h]: Oklch) => [L, c * Math.cos((h * Math.PI) / 180), c * Math.sin((h * Math.PI) / 180)] as const
  /** oklch → gamma-encoded sRGB, 0–1 per channel. */
  function srgb(color: Oklch): [number, number, number] {
    const [L, A, B] = toLab(color)
    const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3
    const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3
    const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3
    const lin = [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s]
    const enc = (v: number) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055)
    return lin.map((v) => enc(Math.min(1, Math.max(0, v)))) as [number, number, number]
  }
  type Rgb = [number, number, number]
  const lum = (rgb: Rgb) => {
    const dec = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    return 0.2126 * dec(rgb[0]) + 0.7152 * dec(rgb[1]) + 0.0722 * dec(rgb[2])
  }
  const contrast = (a: Oklch, b: Oklch | { tint: Rgb }) => {
    const [x, y] = [lum(srgb(a)), lum('tint' in b ? b.tint : srgb(b))]
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
  }
  /** `bg-<color>/<alpha>` over a background: browsers composite in gamma-encoded sRGB. */
  const tint = (color: Oklch, bg: Oklch, alpha: number) => {
    const [c, b] = [srgb(color), srgb(bg)]
    return { tint: c.map((v, i) => v * alpha + b[i]! * (1 - alpha)) as Rgb }
  }
  const css = readFileSync('src/styles/main.css', 'utf8') + readFileSync('src/styles/accents.css', 'utf8')
  function block(selector: string): Record<string, Oklch> {
    const start = css.indexOf(`${selector} {`)
    expect(start, `missing CSS block ${selector}`).toBeGreaterThanOrEqual(0)
    const body = css.slice(start, css.indexOf('}', start))
    const vars: Record<string, Oklch> = {}
    for (const m of body.matchAll(/--([\w-]+):\s*oklch\(([\d.]+) ([\d.]+) ([\d.]+)\)/g)) vars[m[1]!] = [Number(m[2]), Number(m[3]), Number(m[4])]
    return vars
  }
  const light = block(':root')
  const dark = block('.dark')
  const ACCENTS = ['indigo', 'blue', 'violet', 'rose', 'orange', 'green', 'teal', 'zinc']
  const AA = 4.5

  it.each(ACCENTS.flatMap((a) => [[a, 'light'], [a, 'dark']] as const))('%s accent in %s mode', (accent, mode) => {
    const base = mode === 'light' ? light : dark
    const palette = { ...base, ...block(`${mode === 'light' ? '' : '.dark'}:root[data-accent='${accent}']`) }
    const primary = palette.primary!
    const fg = palette['primary-foreground']!
    expect(contrast(fg, primary), 'button text on the accent').toBeGreaterThanOrEqual(AA)
    expect(contrast(primary, base.background!), 'accent text on the page').toBeGreaterThanOrEqual(AA)
    expect(contrast(primary, tint(primary, base.card!, 0.15)), 'accent text on a 15 % tint').toBeGreaterThanOrEqual(AA)
  })

  it.each([
    ['light', light],
    ['dark', dark],
  ] as const)('status and muted text in %s mode', (_mode, t) => {
    expect(contrast(t['muted-foreground']!, t.background!)).toBeGreaterThanOrEqual(AA)
    expect(contrast(t['muted-foreground']!, t.muted!)).toBeGreaterThanOrEqual(AA)
    expect(contrast(t.destructive!, tint(t.destructive!, t.card!, 0.15)), 'destructive badge').toBeGreaterThanOrEqual(AA)
    expect(contrast(t.success!, tint(t.success!, t.card!, 0.15)), 'success badge').toBeGreaterThanOrEqual(AA)
  })
})

describe('scan findings stay fixed', () => {
  const read = (p: string) => readFileSync(p, 'utf8')

  it('slider thumbs receive the slider label', async () => {
    const { default: Slider } = await import('@/components/ui/slider/Slider.vue')
    const single = mount(Slider, { props: { modelValue: [40] }, attrs: { 'aria-label': 'Volume' } })
    expect(single.findAll('[role="slider"]').map((t) => t.attributes('aria-label'))).toEqual(['Volume'])
    const range = mount(Slider, { props: { modelValue: [10, 90] }, attrs: { 'aria-label': 'Price range' } })
    expect(range.findAll('[role="slider"]').map((t) => t.attributes('aria-label'))).toEqual(['Price range minimum', 'Price range maximum'])
  })

  it('hidden file inputs are not nested in other controls and stay out of the tab order', () => {
    for (const file of ['src/components/forms/FileDropzone.vue', 'src/pages/files/FilesPage.vue', 'src/pages/chat/ChatPage.vue']) {
      const input = /<input[^>]*type="file"[^>]*>/.exec(read(file))?.[0] ?? ''
      expect(input, file).toContain('class="hidden"')
      expect(input, file).toMatch(/aria-label="/)
    }
    const dropzone = read('src/components/forms/FileDropzone.vue')
    const zone = dropzone.slice(dropzone.indexOf('role="button"'), dropzone.indexOf('</div>', dropzone.indexOf('role="button"')))
    expect(zone).not.toContain('<input')
  })

  it('scrollable text regions can be reached with the keyboard', () => {
    for (const file of ['src/components/native/LogsCard.vue', 'src/components/native/FileDialogsCard.vue', 'src/components/files/DeviceFileBrowser.vue', 'src/pages/files/FilesPage.vue', 'src/pages/forms/FormsPage.vue']) {
      for (const pre of read(file).match(/<pre\b[^>]*>/g) ?? []) {
        if (!pre.includes('overflow-auto')) continue
        expect(pre, file).toContain('tabindex="0"')
        expect(pre, file).toContain('role="region"')
        expect(pre, file).toMatch(/aria-label=/)
      }
    }
  })

  it('command lists are named and inline links are underlined', () => {
    expect(read('src/pages/components/OverlaysShowcase.vue')).toContain('<CommandList aria-label="Commands">')
    expect(read('src/components/forms/MultiSelect.vue')).toContain('<CommandList aria-label="Options">')
    expect(read('src/components/layout/CommandPalette.vue')).toContain('aria-label="Search results"')
    expect(read('src/pages/auth/AuthPage.vue')).not.toMatch(/class="text-primary[^"]*hover:underline/)
  })

  it('accessible names start with the visible text', () => {
    expect(read('src/components/layout/UserMenu.vue')).toContain('`${initials}, open profile menu`')
    expect(read('src/pages/tables/TablesPage.vue')).toContain('`${row.original.seats} seats, edit`')
  })
})

describe('a11y:check route coverage', () => {
  it('scans every routable page plus the not-found page', () => {
    const scanned = new Set(allRoutes())
    for (const r of buildRoutes()) {
      if (r.path.includes(':pathMatch')) continue
      if (r.redirect) continue
      if (r.path.includes(':slug')) {
        const prefix = r.path.replace('/:slug', '')
        expect([...scanned].some((p) => p.startsWith(`${prefix}/`))).toBe(true)
      } else expect(scanned.has(r.path)).toBe(true)
    }
    expect(scanned.has('/this-page-does-not-exist')).toBe(true)
  })

  it('requires a reason for every allowlist entry', () => {
    const list = JSON.parse(readFileSync('scripts/a11y-allowlist.json', 'utf8')) as { entries: { rule: string; target: string; reason: string }[] }
    for (const e of list.entries) {
      expect(e.rule).toBeTruthy()
      expect(e.target).toBeTruthy()
      expect(e.reason.trim().length).toBeGreaterThan(10)
    }
  })
})
