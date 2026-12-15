import { computed } from 'vue'
import { useRoute, type RouteLocationNormalizedLoaded } from 'vue-router'
import { findSection, sectionGroup } from '@/config/navigation'

export interface Crumb {
  title: string
  to?: string
}

/** Derive breadcrumbs (group › section › page) from route meta and navigation config. */
export function breadcrumbsFor(route: Pick<RouteLocationNormalizedLoaded, 'meta' | 'params'>): Crumb[] {
  const sectionId = route.meta.sectionId
  if (!sectionId) return [{ title: route.meta.title ?? 'Page' }]
  const section = findSection(sectionId)
  if (!section) return []
  const crumbs: Crumb[] = []
  const group = sectionGroup(section.id)
  if (group) crumbs.push({ title: group.title })
  const slug = typeof route.params.slug === 'string' ? route.params.slug : undefined
  const child = slug ? section.children?.find((c) => c.slug === slug) : undefined
  crumbs.push(child ? { title: section.title, to: section.path } : { title: section.title })
  if (child) crumbs.push({ title: child.title })
  return crumbs
}

export function useBreadcrumbs() {
  const route = useRoute()
  return computed(() => breadcrumbsFor(route))
}
