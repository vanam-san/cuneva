import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { createMemoryHistory, createRouter } from 'vue-router'
import { NAV_GROUPS, NAV_SECTIONS, childPath } from '@/config/navigation'
import { START_PAGES } from '@/config/settings'
import { breadcrumbsFor } from '@/composables/useBreadcrumbs'
import { buildRoutes } from '@/router/routes'
import { accessRedirect, type AccessStatus, useAccessStore } from '@/stores/access'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'

const router = () => createRouter({ history: createMemoryHistory(), routes: buildRoutes() })

beforeEach(() => setActivePinia(createPinia()))

describe('navigation config', () => {
  it('has the main sections, then More with the rest, in the project-sheet order', () => {
    expect(NAV_GROUPS.map((g) => g.id)).toEqual(['main', 'more'])
    expect(NAV_GROUPS[0]!.sections.map((s) => s.title)).toEqual(['Dashboard', 'Transactions', 'Accounts', 'Budget', 'Reports', 'Visualizations'])
    expect(NAV_GROUPS[1]!.sections.map((s) => s.title)).toEqual([
      'Schedules', 'Rules', 'Categories', 'Payees', 'Import', 'Backup', 'Settings',
    ])
  })

  it('puts exactly the five main sections in the Android bottom bar', () => {
    expect(NAV_SECTIONS.filter((s) => s.mobilePrimary).map((s) => s.id)).toEqual(['dashboard', 'transactions', 'accounts', 'budget', 'reports'])
  })

  it('labels every section with the phase that delivers it', () => {
    const phases = Object.fromEntries(NAV_SECTIONS.map((s) => [s.id, s.phase]))
    expect(phases).toEqual({
      dashboard: 7, transactions: 5, accounts: 5, budget: 7, reports: 7, visualizations: 7,
      schedules: 6, rules: 6, categories: 5, payees: 5, import: 5, backup: 4, settings: 1,
    })
    for (const s of NAV_SECTIONS) expect(s.features.length, s.id).toBeGreaterThan(0)
  })

  it('has unique section ids, paths and child slugs', () => {
    expect(new Set(NAV_SECTIONS.map((s) => s.id)).size).toBe(NAV_SECTIONS.length)
    expect(new Set(NAV_SECTIONS.map((s) => s.path)).size).toBe(NAV_SECTIONS.length)
    for (const s of NAV_SECTIONS) {
      const slugs = s.children?.map((c) => c.slug) ?? []
      expect(new Set(slugs).size).toBe(slugs.length)
      slugs.forEach((slug) => expect(slug).toMatch(/^[a-z0-9]+(-[a-z0-9]+)*$/))
    }
  })

  it('has the settings pages from the project sheet', () => {
    expect(NAV_SECTIONS.find((s) => s.id === 'settings')?.children?.map((c) => c.slug)).toEqual([
      'general', 'appearance', 'currency', 'security', 'data', 'notifications', 'about',
    ])
  })

  it('offers only real sections as start pages', () => {
    for (const p of START_PAGES) expect(NAV_SECTIONS.some((s) => s.path === p.path), p.path).toBe(true)
  })

  it('keeps no showcase section', () => {
    for (const id of ['charts', 'components', 'tables', 'forms', 'calendar', 'kanban', 'chat', 'files', 'media', 'editors', 'maps', 'auth', 'native']) {
      expect(NAV_SECTIONS.some((s) => s.id === id), id).toBe(false)
    }
  })
})

describe('router', () => {
  it('resolves every section and child page to its section', async () => {
    const r = router()
    for (const section of NAV_SECTIONS) {
      const paths = [section.path, ...(section.children ?? []).map((c) => childPath(section, c.slug))]
      for (const path of paths) {
        await r.push(path)
        expect(r.currentRoute.value.meta.sectionId, path).toBe(section.id)
      }
    }
  }, 30_000)

  it('redirects /settings to the appearance page', async () => {
    const r = router()
    await r.push('/settings')
    expect(r.currentRoute.value.fullPath).toBe('/settings/appearance')
  })

  it('sends unknown child slugs, removed showcase pages and other paths to not-found', async () => {
    const r = router()
    for (const path of ['/settings/not-a-page', '/charts', '/native', '/definitely/missing']) {
      await r.push(path)
      expect(r.currentRoute.value.name, path).toBe('not-found')
    }
  })

  it('renders setup and unlock full-screen, outside the navigation layout', async () => {
    const r = router()
    for (const [path, name] of [['/setup', 'setup'], ['/unlock', 'unlock']] as const) {
      await r.push(path)
      expect(r.currentRoute.value.name).toBe(name)
      expect(r.currentRoute.value.meta.layout).toBe('bare')
      expect(r.currentRoute.value.meta.sectionId).toBeUndefined()
    }
  })
})

describe('access guard', () => {
  const cases: [AccessStatus, string, string | null][] = [
    ['needs-setup', '/', '/setup'],
    ['needs-setup', '/transactions', '/setup'],
    ['needs-setup', '/unlock', '/setup'],
    ['needs-setup', '/setup', null],
    ['locked', '/', '/unlock'],
    ['locked', '/settings/security', '/unlock'],
    ['locked', '/setup', '/unlock'],
    ['locked', '/unlock', null],
    ['unlocked', '/', null],
    ['unlocked', '/budget', null],
    ['unlocked', '/setup', '/'],
    ['unlocked', '/unlock', '/'],
    ['inactive', '/', null],
    ['inactive', '/setup', null],
    ['inactive', '/unlock', null],
  ]
  it.each(cases)('%s: %s → %s', (status, path, expected) => {
    expect(accessRedirect(status, path)).toBe(expected)
  })

  it('starts inactive outside the app (the browser preview has no lock)', () => {
    expect(useAccessStore().status).toBe('inactive')
  })

  it('is wired into the app router', async () => {
    const { router: appRouter } = await import('@/router')
    const access = useAccessStore()
    access.status = 'locked'
    await appRouter.push('/budget')
    expect(appRouter.currentRoute.value.path).toBe('/unlock')
    access.status = 'unlocked'
    await appRouter.push('/setup')
    expect(appRouter.currentRoute.value.path).toBe('/')
    await appRouter.push('/budget')
    expect(appRouter.currentRoute.value.path).toBe('/budget')
  })
})

describe('phase notice', () => {
  it('says which phase delivers the feature', () => {
    const w = mount(PhaseNotice, { props: { phase: 5, feature: 'Transactions' } })
    expect(w.attributes('role')).toBe('status')
    expect(w.text()).toContain('Coming in Phase 5.')
    expect(w.text()).toContain('Transactions')
  })
})

describe('breadcrumbs', () => {
  it('builds group › section › page crumbs', async () => {
    const r = router()
    await r.push('/settings/about')
    expect(breadcrumbsFor(r.currentRoute.value)).toEqual([{ title: 'More' }, { title: 'Settings', to: '/settings' }, { title: 'About' }])
  })

  it('ends with the section for a section root', async () => {
    const r = router()
    await r.push('/budget')
    expect(breadcrumbsFor(r.currentRoute.value)).toEqual([{ title: 'Main' }, { title: 'Budget' }])
  })
})
