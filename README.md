# Tauri Vue UI Template

A cross-platform (Windows, macOS, Linux, Android) UI showcase and reusable application template
built with **Tauri 2, Rust, Vue 3, TypeScript, Vite, Tailwind CSS 4 and shadcn-vue**, using
**Bun** as the only JavaScript runtime, package manager and script runner.

> **Status:** Phases 0–6 are complete (foundation, showcase, native integration, packaging,
> release pipeline, quality pass). Windows and macOS packages are built only by the release
> workflow, which has not run yet.

## Screenshots

### Desktop

The desktop screenshots come from the browser preview, which shows the same UI as the native app.

<p align="center">
  <img src="docs/screenshots/dashboard-light.png" alt="Dashboard in light mode with metric cards, a revenue chart and traffic sources" width="49%">
  <img src="docs/screenshots/dashboard-dark.png" alt="The same dashboard in dark mode" width="49%">
  <br>
  <em>Dashboard in light and dark mode</em>
</p>

<p align="center">
  <img src="docs/screenshots/charts.png" alt="Candlestick chart with moving averages, a zoom slider and a controls panel" width="49%">
  <img src="docs/screenshots/calendar.png" alt="Month view of the calendar with colour-coded event categories" width="49%">
  <br>
  <em>Charts and Calendar</em>
</p>

<p align="center">
  <img src="docs/screenshots/kanban.png" alt="Kanban board with Backlog, To do, In progress and Done columns" width="75%">
  <br>
  <em>Kanban board</em>
</p>

### Android

The Android screenshots come from the Android app running on the Android 17 emulator.

<p align="center">
  <img src="docs/screenshots/android-dashboard.png" alt="Dashboard in the Android app with the top app bar and bottom navigation" width="30%">
  <img src="docs/screenshots/android-drawer.png" alt="Navigation drawer open in the Android app, listing every section" width="30%">
  <img src="docs/screenshots/android-components.png" alt="UI Components page in the Android app with the bottom navigation bar" width="30%">
  <br>
  <em>Dashboard, navigation drawer and UI Components</em>
</p>

## Features

- **Adaptive layouts.** On desktop there is a collapsible sidebar (Ctrl+B), breadcrumbs, a
  command palette (Ctrl/Cmd+K), a notification center and a profile menu. On mobile there is
  a top app bar, a drawer and bottom navigation with safe-area insets.
- **Themes.** Light, dark and system modes, 8 accent colours and an adjustable radius, all
  built on CSS design tokens and applied before first paint.
- **Showcase sections** with seeded, resettable demo data: Dashboard, 19 ECharts demos with
  PNG/SVG export, UI Components, Data Tables (TanStack), Forms (VeeValidate + Zod), Calendar
  (FullCalendar), Kanban, Chat, File Manager, Media Gallery, Editors (Tiptap, Markdown,
  CodeMirror), Maps (Leaflet) and demo-only Authentication flows.
- **Persistence.** The app uses local SQLite with migrations and parameterized queries, and
  works offline. The browser preview uses localStorage instead.
- **Native Playground.** Dialogs, sandboxed files, clipboard, notifications, SQLite CRUD,
  logging and network status run on desktop and Android. Window controls, the tray and a
  global shortcut are desktop only and hidden on Android.
- **Settings.** General, appearance, language, database, storage, a developer log viewer, and
  version and build information read from Rust.
- **Quality.** Global error handling with a page error boundary, a "Skip to content" link,
  WCAG AA colour tokens, an axe-core scan of every route, and tests with Vitest and `cargo test`.

## Quick start

**Docker (no host toolchain):** needs Docker Desktop with the Linux engine. It builds and checks
the frontend and the Linux app.

```powershell
./scripts/docker.ps1 -Build                  # build the toolchain image
./scripts/docker.ps1 bun install
./scripts/docker.ps1 -Ports bun run dev      # http://localhost:1420
```

**Native host:** needs Bun ≥ 1.4.5 (pinned in `.bun-version`), Rust 1.100.1 (minimum 1.92) and the
[Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. Use it to open a
native window on Windows or macOS, or to build their installers.

```bash
bun install
bun run dev          # browser preview at http://localhost:1420
bun run tauri dev    # native window
bun run tauri build  # installers for the current OS
```

**Checks** (prefix with `./scripts/docker.ps1` to run them in Docker):

```bash
bun run lint && bun run typecheck && bun run test && bun run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

Node.js, npm, pnpm and yarn are not used. `bunfig.toml` runs package binaries under Bun.

## Documentation

- [Development guide](doc/development.md): every command, Android builds and signing, release
  file names, versioning, the release workflow, platform status and troubleshooting.
- [Architecture](doc/architecture.md), [technology stack](doc/tech-stack.md),
  [technical log](doc/technical-log.md) and [releases](doc/releases.md).
- [CHANGELOG.md](CHANGELOG.md) and [PROJECT_SHEET.md](PROJECT_SHEET.md) (showcase scope).

**Layout:** the frontend is in `src/` (components, layouts, pages, router, Pinia stores,
services). The Rust backend is in `src-tauri/` (commands, database and migrations,
capabilities, and the generated Android project in `gen/android/`). Version, release and test
scripts are in `scripts/`, and the Docker toolchains are in `docker/`.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) for setup, checks and commit
conventions. [AGENTS.md](AGENTS.md) summarises the project rules for AI agents and humans alike.
See also the [Code of Conduct](CODE_OF_CONDUCT.md), [Security policy](SECURITY.md) and
[Getting help](SUPPORT.md).

## License

[MIT](LICENSE). The app identifier `dev.uitemplate.tauri` is a template placeholder. Change it in
`src-tauri/tauri.conf.json` before you distribute an app built from this template.
