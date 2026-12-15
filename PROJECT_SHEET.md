# Project sheet — Tauri Vue UI Template

Status: in development. Phases 0–2 (foundation and UI showcase) are implemented; native integration, packaging and release automation are planned (Phases 3–6). Agent and contributor rules: [AGENTS.md](AGENTS.md).

| Field | Requirement |
|---|---|
| Product | Universal reusable application template and interactive UI showcase |
| Initial version | 1.0.0 |
| Platforms | Windows, macOS, Linux, Android |
| Runtime / package manager | Bun |
| Frontend | Vue 3, TypeScript, Vite |
| UI | shadcn-vue, Tailwind CSS 4, Lucide |
| Backend | Tauri 2, Rust, Cargo |
| Storage | SQLite, offline-first |
| CI | GitHub Actions |
| Lockfiles | bun.lock and Cargo.lock |

## Scope and boundaries

One shared frontend; adaptive desktop/mobile layouts; real native operations with least privilege. Authentication and chat are local demonstrations, not production services. Basic map demo requires no paid key; external tiles may require connectivity. No remote backend required for core features. Licensed under MIT (see [LICENSE](LICENSE)). The application identifier `dev.uitemplate.tauri` is a template placeholder; change it before distributing your own app.

## 5. Application Navigation and Pages

Build the following complete sections.

### A. Dashboard

Create a visually rich dashboard featuring:

- Revenue statistics.
- User statistics.
- Activity statistics.
- Performance cards.
- Line charts.
- Bar charts.
- Area charts.
- Donut charts.
- Recent transactions.
- Recent activities.
- Progress indicators.
- Date range filters.
- Quick actions.

Use realistic generated demo data.

### B. Charts and Visualizations

Build individual demonstration pages for:

- Line chart.
- Area chart.
- Stacked area chart.
- Bar chart.
- Grouped bar chart.
- Stacked bar chart.
- Horizontal bar chart.
- Pie chart.
- Donut chart.
- Radar chart.
- Scatter chart.
- Bubble chart.
- Heatmap.
- Treemap.
- Funnel chart.
- Gauge chart.
- Candlestick chart.
- Calendar heatmap.
- Geographic visualization where supported.

Each page should demonstrate:

- Different datasets.
- Custom colors.
- Tooltips.
- Legends.
- Responsive resizing.
- Interactive filters.
- Export functionality where appropriate.

### C. UI Components Showcase

Build a comprehensive component library with working examples.

#### Buttons

- Default.
- Primary.
- Secondary.
- Destructive.
- Outline.
- Ghost.
- Link.
- Icon.
- Loading.
- Disabled.
- Different sizes.

#### Forms

- Text input.
- Password input.
- Number input.
- Search input.
- Textarea.
- Select.
- Multi-select.
- Combobox.
- Date picker.
- Date range picker.
- Checkbox.
- Radio group.
- Switch.
- Slider.
- File upload.
- Form validation.
- Multi-step forms.

#### Display components

- Cards.
- Badges.
- Avatars.
- Progress bars.
- Skeleton loaders.
- Separators.
- Alerts.
- Empty states.
- Tooltips.
- Popovers.
- Accordions.
- Collapsible panels.
- Tabs.
- Tables.

#### Overlay components

- Dialogs.
- Alert dialogs.
- Drawers.
- Dropdown menus.
- Context menus.
- Command palette.
- Toast notifications.
- Confirmation dialogs.

Every component should have a dedicated demonstration with multiple variants.

Provide interactive examples and visible controls to change component properties where practical.

### D. Data Tables

Implement:

- Basic table.
- Sortable table.
- Filterable table.
- Searchable table.
- Paginated table.
- Selectable rows.
- Column visibility.
- Column resizing.
- Row actions.
- Bulk actions.
- Editable cells.
- Export to CSV.

Use realistic sample datasets.

### E. Forms Playground

Implement:

- Login form.
- Registration form.
- Profile form.
- Settings form.
- Contact form.
- Multi-step form.
- Complex validation form.
- Dynamic field arrays.

Show validation errors, success states, loading states, and disabled states.

### F. Calendar

Implement:

- Monthly view.
- Weekly view.
- Daily view.
- Event creation.
- Event editing.
- Event deletion.
- Event filtering.

### G. Kanban Board

Implement:

- Multiple columns.
- Drag and drop.
- Task creation.
- Task editing.
- Task deletion.
- Priority labels.
- Due dates.
- Assignees.
- Persistence.

### H. Chat Interface

Create a functional local demonstration featuring:

- Conversation list.
- Chat messages.
- Message composer.
- Search.
- Attachments UI.
- Empty state.
- Responsive layout.

No external messaging service is required.

### I. File Manager

Demonstrate:

- Folder navigation.
- File listing.
- File details.
- File previews where supported.
- Upload and download.
- Search.
- Sorting.
- Context menus.

Include both demo mode and actual native file-system integration.

### J. Media Gallery

Implement:

- Image gallery.
- Grid and list layouts.
- Image preview dialog.
- Image lightbox.
- Video preview.
- Filtering.
- Search.

### K. Editors

Implement:

- Rich text editor.
- Markdown editor.
- Code editor or syntax-highlighted editor.
- Live preview.
- Copy functionality.

### L. Maps

Implement an interactive map demonstration using an appropriate mapping library.

Use sample locations and markers. Do not require a paid API key for the basic demo.

### M. Authentication Showcase

Implement demo-only:

- Login.
- Registration.
- Forgot password.
- Password reset.
- Profile page.
- Session state.

Clearly identify these as demonstration authentication, not production identity management.

### N. Settings

Create complete settings pages:

- General.
- Appearance.
- Notifications.
- Language.
- Database.
- Storage.
- Application information.
- About.
- Developer settings.

### O. Native Tauri Playground

This is a major part of the template.

Demonstrate actual Tauri functionality through working examples:

- Application information.
- Operating system detection.
- File open dialog.
- File save dialog.
- Directory picker.
- File read/write.
- Clipboard.
- System notifications.
- Window minimize.
- Window maximize.
- Window close.
- Window resizing.
- Window positioning.
- System tray on supported desktop platforms.
- Global keyboard shortcuts.
- SQLite database operations.
- Logging.
- Application version.
- Platform detection.
- Network connectivity where supported.

Use Rust commands for native operations where appropriate.

Implement proper permission capabilities and restrict access to only what the application needs.

Clearly distinguish desktop-only and mobile-supported features.

Never make desktop-only controls crash on Android.


## Success criteria

All listed demos are functional, responsive and accessible. Persistence survives restart. Native controls are gated by platform support. Releases contain verified versioned artifacts and checksums. See ACCEPTANCE_CHECKLIST.md for verification gates.
