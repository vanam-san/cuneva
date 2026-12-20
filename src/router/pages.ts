import type { RouteComponent } from 'vue-router'

type Loader = () => Promise<RouteComponent | { default: RouteComponent }>

export interface SectionPages {
  /** Page for the section root, e.g. `/budget`. */
  index: Loader
  /** Page for `/<section>/:slug`; receives `slug` as a prop. Defaults to `index`. */
  child?: Loader
  /** Page for one record, `/<section>/:id` (sections without child pages); receives `id`. */
  detail?: Loader
}

const SectionPage: Loader = () => import('@/pages/SectionPage.vue')

/**
 * Section id → page components. Sections without an entry use the generic
 * SectionPage, which labels them with their delivery phase.
 */
export const SECTION_PAGES: Record<string, SectionPages> = {
  dashboard: { index: () => import('@/pages/dashboard/DashboardPage.vue') },
  budget: { index: () => import('@/pages/budget/BudgetPage.vue') },
  reports: { index: () => import('@/pages/reports/ReportsPage.vue') },
  visualizations: { index: () => import('@/pages/visualizations/VisualizationsPage.vue') },
  transactions: { index: () => import('@/pages/transactions/TransactionsPage.vue') },
  accounts: {
    index: () => import('@/pages/accounts/AccountsPage.vue'),
    detail: () => import('@/pages/accounts/AccountDetailPage.vue'),
  },
  categories: { index: () => import('@/pages/categories/CategoriesPage.vue') },
  payees: { index: () => import('@/pages/payees/PayeesPage.vue') },
  schedules: { index: () => import('@/pages/schedules/SchedulesPage.vue') },
  rules: { index: () => import('@/pages/rules/RulesPage.vue') },
  import: { index: () => import('@/pages/import/ImportPage.vue') },
  backup: { index: () => import('@/pages/backup/BackupPage.vue') },
  settings: { index: () => import('@/pages/settings/SettingsPage.vue') },
}

export function pagesFor(sectionId: string): Required<Omit<SectionPages, 'detail'>> & Pick<SectionPages, 'detail'> {
  const pages = SECTION_PAGES[sectionId]
  return {
    index: pages?.index ?? SectionPage,
    child: pages?.child ?? pages?.index ?? SectionPage,
    detail: pages?.detail,
  }
}
