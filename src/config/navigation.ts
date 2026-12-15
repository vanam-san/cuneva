import {
  ChartAreaIcon,
  CalendarDaysIcon,
  ComponentIcon,
  CpuIcon,
  FileCodeIcon,
  FolderOpenIcon,
  ImagesIcon,
  KanbanIcon,
  KeyRoundIcon,
  LayoutDashboardIcon,
  MapIcon,
  MessagesSquareIcon,
  SettingsIcon,
  TableIcon,
  TextCursorInputIcon,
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
 */
export const NAV_GROUPS: NavGroup[] = [
  {
    id: 'overview',
    title: 'Overview',
    sections: [
      {
        id: 'dashboard',
        title: 'Dashboard',
        path: '/',
        icon: LayoutDashboardIcon,
        phase: 2,
        mobilePrimary: true,
        description: 'Revenue, user and activity analytics with filters and quick actions.',
        features: [
          'Revenue, user and activity statistics',
          'Performance cards and progress indicators',
          'Line, bar, area and donut charts',
          'Recent transactions and activities',
          'Date range filters and quick actions',
        ],
      },
      {
        id: 'charts',
        title: 'Charts',
        path: '/charts',
        icon: ChartAreaIcon,
        phase: 2,
        description: 'Interactive Apache ECharts demonstrations with filters, legends and export.',
        features: ['Different datasets', 'Custom colors', 'Tooltips and legends', 'Responsive resizing', 'Interactive filters', 'Image export'],
        children: leaves([
          'Line', 'Area', 'Stacked Area', 'Bar', 'Grouped Bar', 'Stacked Bar', 'Horizontal Bar',
          'Pie', 'Donut', 'Radar', 'Scatter', 'Bubble', 'Heatmap', 'Treemap', 'Funnel', 'Gauge',
          'Candlestick', 'Calendar Heatmap', 'Geographic',
        ]),
      },
    ],
  },
  {
    id: 'components',
    title: 'Components',
    sections: [
      {
        id: 'components',
        title: 'UI Components',
        path: '/components',
        icon: ComponentIcon,
        phase: 2,
        mobilePrimary: true,
        description: 'Every reusable component with variants and live property controls.',
        features: ['Buttons', 'Form controls', 'Display components', 'Overlay components'],
        children: leaves(['Buttons', 'Form Controls', 'Display', 'Overlays']),
      },
      {
        id: 'tables',
        title: 'Data Tables',
        path: '/tables',
        icon: TableIcon,
        phase: 2,
        description: 'TanStack Table examples from basic to fully featured.',
        features: [
          'Sorting, filtering, searching and pagination',
          'Row selection and bulk actions',
          'Column visibility and resizing',
          'Row actions and editable cells',
          'CSV export',
        ],
      },
      {
        id: 'forms',
        title: 'Forms Playground',
        path: '/forms',
        icon: TextCursorInputIcon,
        phase: 2,
        description: 'VeeValidate + Zod forms with validation, loading and success states.',
        features: ['Registration with async and cross-field validation', 'Checkout with conditional fields', 'Team invite with a dynamic field array'],
      },
    ],
  },
  {
    id: 'apps',
    title: 'Applications',
    sections: [
      {
        id: 'calendar',
        title: 'Calendar',
        path: '/calendar',
        icon: CalendarDaysIcon,
        phase: 2,
        description: 'Month, week and day views with event management.',
        features: ['Monthly, weekly and daily views', 'Create, edit and delete events', 'Event filtering'],
      },
      {
        id: 'kanban',
        title: 'Kanban',
        path: '/kanban',
        icon: KanbanIcon,
        phase: 2,
        description: 'Drag-and-drop task board with priorities, due dates and assignees.',
        features: ['Multiple columns', 'Drag and drop', 'Task CRUD', 'Priority labels, due dates, assignees', 'Persistence'],
      },
      {
        id: 'chat',
        title: 'Chat',
        path: '/chat',
        icon: MessagesSquareIcon,
        phase: 2,
        description: 'Local-only messaging interface demonstration.',
        features: ['Conversation list', 'Messages and composer', 'Search', 'Attachments UI', 'Empty state'],
      },
      {
        id: 'files',
        title: 'File Manager',
        path: '/files',
        icon: FolderOpenIcon,
        phase: 2,
        description: 'Demo file system plus scoped native file-system integration.',
        features: ['Folder navigation and listing', 'Details and previews', 'Upload and download', 'Search and sorting', 'Context menus'],
      },
      {
        id: 'media',
        title: 'Media Gallery',
        path: '/media',
        icon: ImagesIcon,
        phase: 2,
        description: 'Image and video gallery with lightbox and filters.',
        features: ['Grid and list layouts', 'Preview dialog and lightbox', 'Video preview', 'Filtering and search'],
      },
      {
        id: 'editors',
        title: 'Editors',
        path: '/editors',
        icon: FileCodeIcon,
        phase: 2,
        description: 'Rich text, Markdown and code editing with live preview.',
        features: ['Tiptap rich text editor', 'Markdown editor with live preview', 'Syntax-highlighted code editor', 'Copy to clipboard'],
      },
      {
        id: 'maps',
        title: 'Maps',
        path: '/maps',
        icon: MapIcon,
        phase: 2,
        description: 'Leaflet map with sample locations. No API key required.',
        features: ['Interactive map', 'Sample markers and popups', 'Location list'],
      },
    ],
  },
  {
    id: 'system',
    title: 'System',
    sections: [
      {
        id: 'auth',
        title: 'Authentication',
        path: '/auth',
        icon: KeyRoundIcon,
        phase: 2,
        badge: 'Demo',
        description: 'Demonstration-only authentication flows. Not production identity management.',
        features: ['Login and registration', 'Forgot and reset password', 'Profile page', 'Session state'],
        children: leaves(['Login', 'Register', 'Forgot Password', 'Reset Password', 'Profile']),
      },
      {
        id: 'native',
        title: 'Native Playground',
        path: '/native',
        icon: CpuIcon,
        phase: 3,
        mobilePrimary: true,
        description: 'Real Tauri APIs: dialogs, files, clipboard, notifications, windows, SQLite and more.',
        features: [
          'App, OS and platform information',
          'File dialogs and file read/write',
          'Clipboard and notifications',
          'Window controls and system tray (desktop)',
          'Global shortcuts (desktop)',
          'SQLite operations and logging',
          'Network connectivity',
        ],
      },
      {
        id: 'settings',
        title: 'Settings',
        path: '/settings',
        icon: SettingsIcon,
        phase: 1,
        mobilePrimary: true,
        description: 'Application preferences, persisted locally.',
        features: ['General', 'Appearance', 'Notifications', 'Language', 'Database', 'Storage', 'Updates', 'About', 'Developer'],
        children: leaves(['General', 'Appearance', 'Notifications', 'Language', 'Database', 'Storage', 'Updates', 'About', 'Developer']),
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

/** Absolute path of a child page, e.g. `/charts/line`. */
export function childPath(section: NavSection, slug: string): string {
  return `${section.path === '/' ? '' : section.path}/${slug}`
}
