import type { RouteRecordRaw } from 'vue-router'
import { NAV_SECTIONS } from '@/config/navigation'
import { SETUP_PATH, UNLOCK_PATH } from '@/stores/access'
import { pagesFor } from './pages'

declare module 'vue-router' {
  interface RouteMeta {
    /** Navigation section this route belongs to. */
    sectionId?: string
    title?: string
    /** 'bare' renders the page full-screen without navigation (setup, unlock). */
    layout?: 'bare'
  }
}

/** Build the route table from the navigation config so they can never drift apart. */
export function buildRoutes(): RouteRecordRaw[] {
  const routes: RouteRecordRaw[] = []

  for (const section of NAV_SECTIONS) {
    const meta = { sectionId: section.id, title: section.title }
    const pages = pagesFor(section.id)
    const firstChild = section.children?.[0]

    if (section.id === 'settings' && firstChild) {
      // Settings always shows a sub-page; default to Appearance.
      routes.push({ path: section.path, redirect: `${section.path}/appearance` })
    } else {
      routes.push({ path: section.path, name: section.id, component: pages.index, meta })
    }

    if (pages.detail && !section.children?.length) {
      routes.push({
        path: `${section.path}/:id`,
        name: `${section.id}-detail`,
        component: pages.detail,
        props: (route) => ({ id: route.params.id }),
        meta,
      })
    }

    if (section.children?.length) {
      const slugs = new Set(section.children.map((c) => c.slug))
      routes.push({
        path: `${section.path}/:slug`,
        name: `${section.id}-child`,
        component: pages.child,
        props: (route) => ({ slug: route.params.slug }),
        meta,
        beforeEnter: (to) =>
          typeof to.params.slug === 'string' && slugs.has(to.params.slug)
            ? true
            : { name: 'not-found', params: { pathMatch: to.path.slice(1).split('/') } },
      })
    }
  }

  routes.push(
    { path: SETUP_PATH, name: 'setup', component: () => import('@/pages/access/SetupPage.vue'), meta: { title: 'Set up', layout: 'bare' } },
    { path: UNLOCK_PATH, name: 'unlock', component: () => import('@/pages/access/UnlockPage.vue'), meta: { title: 'Unlock', layout: 'bare' } },
  )

  routes.push({
    path: '/:pathMatch(.*)*',
    name: 'not-found',
    component: () => import('@/pages/NotFoundPage.vue'),
    meta: { title: 'Not found' },
  })

  return routes
}
