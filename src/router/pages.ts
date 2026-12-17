import type { RouteComponent } from 'vue-router'

type Loader = () => Promise<RouteComponent | { default: RouteComponent }>

export interface SectionPages {
  /** Page for the section root, e.g. `/budget`. */
  index: Loader
  /** Page for `/<section>/:slug`; receives `slug` as a prop. Defaults to `index`. */
  child?: Loader
}

const SectionPage: Loader = () => import('@/pages/SectionPage.vue')

/**
 * Section id → page components. Sections without an entry use the generic
 * SectionPage, which labels them with their delivery phase.
 */
export const SECTION_PAGES: Record<string, SectionPages> = {
  backup: { index: () => import('@/pages/backup/BackupPage.vue') },
  settings: { index: () => import('@/pages/settings/SettingsPage.vue') },
}

export function pagesFor(sectionId: string): Required<SectionPages> {
  const pages = SECTION_PAGES[sectionId]
  return { index: pages?.index ?? SectionPage, child: pages?.child ?? pages?.index ?? SectionPage }
}
