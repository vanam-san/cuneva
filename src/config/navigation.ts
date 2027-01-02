import {
  ArrowLeftRightIcon,
  ChartNetworkIcon,
  CalendarClockIcon,
  ChartPieIcon,
  DatabaseBackupIcon,
  FileUpIcon,
  LayoutDashboardIcon,
  PiggyBankIcon,
  SettingsIcon,
  StoreIcon,
  TagsIcon,
  WalletIcon,
  WandSparklesIcon,
} from '@lucide/vue'
import type { NavGroup, NavSection } from '@/types/navigation'

const leaves = (titles: string[]) =>
  titles.map((title) => ({
    title,
    slug: title
      .toLowerCase()
      .replace(/&/g, 'and')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, ''),
  }))

/**
 * Single source of truth for navigation. The router, sidebar, mobile drawer,
 * bottom bar, breadcrumbs and command palette are all derived from this list.
 * `phase` is the delivery phase (DEVELOPMENT_PHASES.md) in which a section
 * becomes functional; until then it renders a "Coming in Phase N" state.
 */
export const NAV_GROUPS: NavGroup[] = [
  {
    id: 'main',
    title: 'Main',
    sections: [
      {
        id: 'dashboard',
        title: 'Dashboard',
        path: '/',
        icon: LayoutDashboardIcon,
        phase: 7,
        mobilePrimary: true,
        description: 'This month at a glance: spending against budget, balances and what is coming up.',
        features: ['Spending vs. budget this month', 'Account balances and net worth', 'Upcoming scheduled items', 'Recent transactions'],
      },
      {
        id: 'transactions',
        title: 'Transactions',
        path: '/transactions',
        icon: ArrowLeftRightIcon,
        phase: 5,
        mobilePrimary: true,
        description: 'Every expense, income and transfer, with splits, search and filters.',
        features: [
          'Quick-add with a large amount pad',
          'Transfers between accounts and split transactions',
          'Cleared and reconciled states',
          'Search and filters by date, account, category, payee, tag and amount',
          'Day, week and month views',
          'Bulk edit and delete',
        ],
      },
      {
        id: 'accounts',
        title: 'Accounts',
        path: '/accounts',
        icon: WalletIcon,
        phase: 5,
        mobilePrimary: true,
        description: 'Cash, bank, card, loan and asset accounts, with balances and net worth.',
        features: ['Create, edit and archive accounts', 'Balances per account and in total', 'Net worth (assets minus liabilities)', 'Off-budget and foreign-currency accounts'],
      },
      {
        id: 'budget',
        title: 'Budget',
        path: '/budget',
        icon: PiggyBankIcon,
        phase: 7,
        mobilePrimary: true,
        description: 'A monthly envelope budget: give every rupee a job.',
        features: ['Assigned, activity and available per category', '"To budget" amount', 'Rollover per category', 'Copy last month', 'Overspending warnings'],
      },
      {
        id: 'reports',
        title: 'Reports',
        path: '/reports',
        icon: ChartPieIcon,
        phase: 7,
        mobilePrimary: true,
        description: 'Where your money goes, over any date range.',
        features: ['Spending by category', 'Income vs. expense', 'Cash flow', 'Net worth over time', 'Trends', 'Export to PNG or CSV'],
      },
      {
        id: 'visualizations',
        title: 'Visualizations',
        path: '/visualizations',
        icon: ChartNetworkIcon,
        phase: 7,
        description: 'Your money drawn more ways: where it flowed, when and with whom.',
        features: [
          'Where the money went (income to spending)',
          'Daily spending calendar',
          'This month against last month',
          'Spending by group and category',
          'Top payees and tags',
          'Spending by weekday',
          'Income sources and account balances',
        ],
      },
    ],
  },
  {
    id: 'more',
    title: 'More',
    sections: [
      {
        id: 'schedules',
        title: 'Schedules',
        path: '/schedules',
        icon: CalendarClockIcon,
        phase: 6,
        description: 'Bills and income that recur.',
        features: ['Recurring templates', 'Upcoming list', 'Post now or skip', 'Auto-post on app open', 'Local reminders for due bills'],
      },
      {
        id: 'rules',
        title: 'Rules',
        path: '/rules',
        icon: WandSparklesIcon,
        phase: 6,
        description: 'Categorise new and imported transactions automatically.',
        features: ['Ordered conditions and actions', 'Preview matches', 'Apply to past transactions'],
      },
      {
        id: 'categories',
        title: 'Categories',
        path: '/categories',
        icon: TagsIcon,
        phase: 5,
        description: 'Expense and income categories, grouped, plus free tags.',
        features: ['Category groups', 'Hide categories', 'Tags'],
      },
      {
        id: 'payees',
        title: 'Payees',
        path: '/payees',
        icon: StoreIcon,
        phase: 5,
        description: 'Merchants and people you pay or get paid by.',
        features: ['Default category per payee', 'Merge duplicate payees'],
      },
      {
        id: 'import',
        title: 'Import',
        path: '/import',
        icon: FileUpIcon,
        phase: 5,
        description: 'Bring in bank statements and export your transactions.',
        features: ['CSV with saved column mapping', 'OFX/QFX, QIF, CAMT.053 and MT940', 'Preview and duplicate detection', 'Undo an import', 'Export to CSV, XLSX and JSON'],
      },
      {
        id: 'backup',
        title: 'Backup',
        path: '/backup',
        icon: DatabaseBackupIcon,
        phase: 4,
        description: 'One portable backup file that restores on any phone, tablet or computer with Cuneva.',
        features: ['Export a .cunevabak file', 'Restore from a backup', 'Automatic daily backups on this device', 'Safety backup before every restore'],
      },
      {
        id: 'settings',
        title: 'Settings',
        path: '/settings',
        icon: SettingsIcon,
        phase: 1,
        description: 'Preferences, stored only on this device.',
        features: ['General', 'Appearance', 'Currency', 'Security', 'Data', 'Notifications', 'About'],
        children: leaves(['General', 'Appearance', 'Currency', 'Security', 'Data', 'Notifications', 'About']),
      },
    ],
  },
]

export const NAV_SECTIONS: NavSection[] = NAV_GROUPS.flatMap((g) => g.sections)

export function findSection(id: string): NavSection | undefined {
  return NAV_SECTIONS.find((s) => s.id === id)
}

export function sectionGroup(sectionId: string): NavGroup | undefined {
  return NAV_GROUPS.find((g) => g.sections.some((s) => s.id === sectionId))
}

/** Absolute path of a child page, e.g. `/settings/general`. */
export function childPath(section: NavSection, slug: string): string {
  return `${section.path === '/' ? '' : section.path}/${slug}`
}
