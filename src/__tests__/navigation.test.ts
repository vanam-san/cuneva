import { describe, expect, it } from 'vitest'
import { createMemoryHistory, createRouter } from 'vue-router'
import { NAV_SECTIONS, childPath } from '@/config/navigation'
import { breadcrumbsFor } from '@/composables/useBreadcrumbs'
import { buildRoutes } from '@/router/routes'

const router = () => createRouter({ history: createMemoryHistory(), routes: buildRoutes() })

describe('navigation config', () => {
  it('covers all 15 showcase sections from the project sheet', () => {
    expect(NAV_SECTIONS).toHaveLength(15)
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

  it('lists all 19 chart types', () => {
    expect(NAV_SECTIONS.find((s) => s.id === 'charts')?.children).toHaveLength(19)
  })
})

describe('router', () => {
  // Pushing a route loads its real page module (ECharts, FullCalendar, Tiptap…), so allow more time.
  it('resolves every section and child page to its section', async () => {
    const r = router()
    for (const section of NAV_SECTIONS) {
      const paths = [section.path, ...(section.children ?? []).map((c) => childPath(section, c.slug))]
      for (const path of paths) {
        await r.push(path)
        expect(r.currentRoute.value.meta.sectionId, path).toBe(section.id)
      }
    }
  }, 60_000)

  it('redirects /settings to the appearance page', async () => {
    const r = router()
    await r.push('/settings')
    expect(r.currentRoute.value.fullPath).toBe('/settings/appearance')
  })

  it('sends unknown child slugs and paths to not-found', async () => {
    const r = router()
    await r.push('/charts/not-a-chart')
    expect(r.currentRoute.value.name).toBe('not-found')
    await r.push('/definitely/missing')
    expect(r.currentRoute.value.name).toBe('not-found')
  })
})

describe('breadcrumbs', () => {
  it('builds group › section › page crumbs', async () => {
    const r = router()
    await r.push('/charts/candlestick')
    expect(breadcrumbsFor(r.currentRoute.value)).toEqual([
      { title: 'Overview' },
      { title: 'Charts', to: '/charts' },
      { title: 'Candlestick' },
    ])
  })

  it('ends with the section for a section root', async () => {
    const r = router()
    await r.push('/kanban')
    expect(breadcrumbsFor(r.currentRoute.value)).toEqual([{ title: 'Applications' }, { title: 'Kanban' }])
  })
})
