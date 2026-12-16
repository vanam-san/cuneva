# Architecture

Generated from the repository structure at commit `f23f933` plus the uncommitted release-tag
workflow. Refresh when components or their relationships change.

```mermaid
flowchart TB
  subgraph Frontend["Vue 3 frontend (src/) — runs in the system WebView"]
    main["main.ts<br/>await initStorage() → error handlers → Pinia + Router → mount<br/>startup failure → lib/startupError fallback screen"]
    app["App.vue<br/>adaptive layout switch (async, with load-error fallback),<br/>Toaster, CommandPalette, ConfirmDialog"]
    subgraph Layouts["layouts/"]
      desktop["DesktopLayout<br/>SkipLink + SidebarProvider + AppSidebar + AppTopbar<br/>ErrorBoundary around the routed page"]
      mobile["MobileLayout<br/>SkipLink + MobileTopBar + MobileDrawer + MobileBottomNav<br/>ErrorBoundary around the routed page"]
    end
    chrome["components/layout/<br/>sidebar · topbar · breadcrumbs · theme · notifications<br/>UserMenu (session-aware) · CommandPalette · Mobile*"]
    shared["components/ shared · forms · charts · dashboard · editors · showcase<br/>native (playground cards) · files (DeviceFileBrowser)"]
    ui["components/ui/<br/>shadcn-vue (reka-ui) primitives"]
    pages["pages/<br/>dashboard · charts · components · tables · forms · calendar · kanban<br/>chat · files · media · editors · maps · auth · native · settings"]
    navcfg["config/navigation.ts<br/>single source of truth for sections"]
    router["router/routes.ts + pages.ts<br/>routes built from navigation; section → page map"]
    data["data/<br/>seeded demo generators + pure helpers"]
    lib["lib/<br/>random · demoData · export (CSV, native save) · format · markdown<br/>echarts registry · cssColor · worldMap · dates"]
    stores["stores/<br/>appearance · settings · session · notifications · ui"]
    composables["composables/<br/>usePersistentState · useNativeAction · useConfirm · useChartTheme<br/>usePlatform · useAppInfo · useBreadcrumbs · useActiveSection<br/>useBackDismiss (Android back button)"]
    subgraph Services["services/"]
      storage["storage.ts<br/>appStorage: in-memory cache, ordered write-back,<br/>one-time localStorage import, resetDemoData"]
      dbsvc["db.ts<br/>typed invoke() wrappers for Rust commands"]
      native["native.ts<br/>dialog · fs · clipboard · notification · os · window<br/>global-shortcut · log wrappers + platform gating"]
      errors["errors.ts<br/>global error handlers → log + toast<br/>chunk-load reload once per version"]
    end
  end

  subgraph Backend["Tauri 2 / Rust backend (src-tauri/)"]
    rlib["lib.rs<br/>Builder: plugins, invoke handler, setup<br/>(open DB, create sandbox dir, tray on desktop)"]
    cmds["commands/<br/>app.rs: app_info<br/>db.rs: kv_* · notes_* · activity_* · db_info/vacuum/reset<br/>system.rs: storage_info · read_recent_logs · ipc_ping · tray_*"]
    dbmod["database/<br/>Database (Mutex&lt;Connection&gt;, WAL)<br/>migrations.rs (PRAGMA user_version) · repo.rs · seed.rs"]
    migr["migrations/0001_init.sql<br/>settings · demo_state · notes · activity_log"]
    tray["tray.rs (cfg desktop)<br/>Show / Hide / Quit"]
    plugins["plugins: log · os · dialog · fs · persisted-scope<br/>clipboard-manager · notification · global-shortcut (desktop)"]
    caps["capabilities/<br/>default.json (all platforms, fs scope $APPDATA/sandbox)<br/>desktop.json (windows, macOS, linux: window, shortcut, tray action)<br/>mobile.json (android, iOS: app exit for the back button)"]
    android["gen/android/<br/>Gradle project from tauri android init<br/>release signing from keystore.properties / env"]
    buildrs["build.rs<br/>AppManifest: app commands need explicit allow-* grants"]
  end

  sqlite[("SQLite file<br/>$APPDATA/cuneva.db")]
  ls[("localStorage<br/>cuneva:appearance (pre-paint)<br/>browser preview: settings + demo keys")]
  fsys[("File system<br/>$APPDATA/sandbox + user-picked paths")]
  osm(["OpenStreetMap tile server"])

  main --> storage & errors
  errors --> native
  main --> app --> desktop & mobile
  desktop & mobile --> chrome --> ui
  desktop & mobile --> pages --> shared --> ui
  navcfg --> router & chrome & pages
  router --> pages
  pages --> data & lib & composables & stores
  shared --> native & dbsvc
  stores & composables --> storage
  storage --> dbsvc
  storage -- "browser preview" --> ls
  stores -- "appearance" --> ls
  lib --> native
  dbsvc -- "invoke (IPC)" --> rlib --> cmds --> dbmod --> sqlite
  migr --> dbmod
  native -- "plugin IPC" --> plugins --> fsys
  rlib --> tray & plugins
  caps -. "permits" .-> cmds & plugins
  buildrs -. "generates allow-* permissions" .-> caps
  pages -- "Maps page: tile images" --> osm

  subgraph Tooling["Tooling"]
    bun["Bun 1.4.5<br/>install · scripts · vite · vitest · eslint · vue-tsc · tauri CLI"]
    docker["Docker toolchain image<br/>+ Xvfb, D-Bus, WebKitWebDriver, tauri-driver"]
    wdlib["scripts/lib/tauri-webdriver.ts<br/>Xvfb + tauri-driver session harness"]
    smoke["scripts/smoke-native.ts<br/>two launches via WebDriver, restart persistence"]
    a11y["scripts/a11y-check.ts<br/>axe-core in the real webview: every route,<br/>1440/375 px, light/dark → test-results/a11y-report.json"]
    version["VERSION → package.json, tauri.conf.json, Cargo.toml, Cargo.lock, CHANGELOG<br/>scripts/version.ts (bump) · scripts/release-check.ts (tag, changelog, versionCode, bump vs commits)"]
    androidimg["Android toolchain image<br/>JDK 25 LTS · SDK 37 · NDK r30 · Rust Android targets<br/>(+ headless emulator target)"]
    winimg["Windows cross-compile image<br/>NSIS 3.11 · clang/lld 19.1.7 · cargo-xwin 0.19.2<br/>x86_64-pc-windows-msvc → NSIS setup.exe"]
    collect["scripts/collect-bundles.ts<br/>bundles → dist-artifacts/Cuneva_&lt;ver&gt;_&lt;arch&gt;.*"]
    manifest["scripts/release-manifest.ts<br/>name gate · SHA256SUMS.txt · release-manifest.json"]
    notes["scripts/release-notes.ts<br/>changelog groups · downloads table · compare link"]
  end
  docker --> bun --> smoke & a11y
  smoke & a11y --> wdlib
  docker --> androidimg -- "tauri android build" --> android
  docker --> winimg -- "tauri build --runner cargo-xwin" --> collect
  Backend -- "bundle/ outputs" --> collect
  android -- "APK / AAB" --> collect
  collect --> manifest

  subgraph GitHub["GitHub Actions (.github/workflows/)"]
    ci["ci.yml (PR, push to master)<br/>Bun: lint · typecheck · test · build · release:check<br/>Linux/Windows/macOS: fmt · clippy · cargo test · tauri build --debug"]
    tagwf["release-tag.yml (push to master changing VERSION)<br/>skip if tagged → release:check --release (bump vs commits)<br/>→ tag merge commit vX.Y.Z → call release.yml"]
    rel["release.yml (called with the tag, pushed tag, or manual dry run)<br/>validate → build Windows · macOS ×2 · Linux · Android<br/>→ collect + gate → checksums + manifest → notes → draft release"]
    androidwf["android-build.yml (workflow_call)<br/>setup-gradle cache · Gradle 429 retries · tauri android build<br/>debug APK (CI) or release APK + AAB (release)"]
    gcache[("GitHub Actions cache<br/>Gradle downloads, saved on master")]
    secrets[("Repository secrets<br/>optional Windows / Apple signing<br/>Android release keystore (required for a release)<br/>optional Android debug keystore")]
  end
  ci -. "runs" .-> bun
  ci -- "debug: true → debug APK artifact" --> androidwf
  rel -- "debug: false → release-android-arm64" --> androidwf
  androidwf <-. "restore / save" .-> gcache
  androidwf -- "bundles:collect" --> collect
  rel -- "release:check --release --tag" --> version
  tagwf -- "release:check --release --tag" --> version
  tagwf -- "workflow_call (tag)" --> rel
  secrets -. "signing secrets, passed explicitly" .-> tagwf
  rel -- "bun run tauri build / tauri android build" --> collect
  rel --> manifest
  rel --> notes
  secrets -. "signing env" .-> rel
  secrets -. "only the Android keystore secrets" .-> androidwf
  bun --> Frontend
  bun -- "tauri build: beforeBuildCommand = bun run build" --> Backend
  wdlib -. "drives" .-> Backend
```

## Responsibilities

- **Navigation config** (`src/config/navigation.ts`) defines the 15 showcase sections. The router,
  sidebar, mobile drawer, bottom bar, breadcrumbs and command palette all derive from it. Every
  section now has a page in `src/router/pages.ts`.
- **Persistence.** `services/storage.ts` provides `appStorage`, the storage object behind
  `usePersistentState` (demo state, `cuneva:demo:*`) and the settings store
  (`cuneva:settings`).
  - **In the Tauri app:** `initStorage()` loads both SQLite key/value tables into memory before
    the app mounts, so reads stay synchronous. Writes are coalesced per key and sent to Rust in
    order. On first launch, data from earlier localStorage-only versions is imported once. If
    SQLite fails, the app falls back to localStorage and reports the error in Settings → Database.
  - **In a browser:** the same keys use localStorage.
  - **Appearance** always stays in localStorage, because `index.html` reads it before first paint.
- **Demo reset** (`resetDemoData`) flushes pending writes, then calls `db_reset_demo`. That
  clears `demo_state`, re-seeds the demo notes and restarts the activity log, while keeping
  settings. Finally it resets live stores.
- **Database** (`src-tauri/src/database`). One connection runs behind a mutex, with WAL,
  foreign keys and a busy timeout.
  - **Migrations:** numbered `.sql` files are compiled in and tracked by `PRAGMA user_version`.
    Each runs in its own transaction, and a schema newer than the build is refused.
  - **Repository functions:** every value is bound as a parameter. Table names come only from a
    fixed enum, and inputs are length-checked. LIKE wildcards in searches are escaped.
- **Commands** are `async` (they run off the main thread) and return `AppError`, which is
  serialised as a plain message.
- **Native APIs** (`services/native.ts`) wrap the plugins. Every call either works or throws
  `UnsupportedError` with a reason. Cards label themselves "Desktop + Android" or "Desktop only",
  and desktop-only controls never call into the plugin on Android.
- **Permissions.**
  - `build.rs` declares an app manifest, so every app command needs an explicit `allow-*` grant.
  - `default.json` grants explicit plugin permissions (no plugin-wide defaults except `core` and
    `log`). It scopes file access without a dialog to `$APPDATA/sandbox/**`.
  - Files and folders picked in dialogs are added to the scope. `persisted-scope` remembers them
    across restarts.
  - `desktop.json` (Windows, macOS, Linux only) grants window control, global shortcut and the
    debug tray action.
- **Exports** (`lib/export.ts`) use the native save dialog plus `fs` in the Tauri app, and a
  browser download otherwise.
- **Security.**
  - **Markdown preview:** raw HTML is disabled, and the output is sanitised with DOMPurify.
  - **CSV export:** fields are escaped per RFC 4180, and formula-like values are prefixed.
  - **Remote origins:** the only one is OpenStreetMap tiles (images only).
  - **Native code:** the tray test command refuses to run in release builds.
- **Versioning and releases.**
  - `VERSION` is the single source of truth. `scripts/version.ts` rewrites the mirrored files as
    text (only the version line changes) and rolls `CHANGELOG.md`. The rules live in
    `scripts/lib/versioning.ts`.
  - The Android versionCode is derived from the version by the Tauri CLI; release checks keep it
    increasing by requiring each release to be newer than every earlier `v*` tag.
  - `scripts/lib/release-manifest.ts` is the release name gate. `collect-bundles.ts`,
    `release-manifest.ts` and the release workflow all apply it, so no file without the product,
    version and a real architecture in its name can be published.
  - The bump follows Semantic Versioning from the Conventional Commits since the last tag
    (breaking → major, `feat` → minor, `fix`/`perf` → patch). `version:auto` applies it, and
    `release:check` refuses a smaller bump.
  - The tag goes out with the release PR: `release-tag.yml` tags the merge commit when `VERSION`
    changes on `master` and calls `release.yml`. The release workflow only creates a draft
    release; publishing is a manual step.
- **Error handling.**
  - `services/errors.ts` installs `app.config.errorHandler`, `router.onError` and window
    `unhandledrejection` / `error` / `vite:preloadError` listeners. Every error is written to the
    log (native log file in the app, console in a browser) and shown as a toast; identical toasts
    within 2 s are merged.
  - Errors before mount render `lib/startupError.ts`, a dependency-free fallback screen with a
    Reload button.
  - `ErrorBoundary` wraps the routed page in both layouts. Setup and render failures replace the
    page with `LoadErrorState` ("Try again", "Back to dashboard"); event-handler and watcher
    errors leave the page and go to the global handler. The card clears on navigation.
  - A failed lazy chunk (stale files after an update) triggers one reload per app version,
    tracked in `sessionStorage`, so it can never loop.
- **Accessibility checks.** `scripts/a11y-check.ts` reuses the WebDriver harness of the smoke
  test, injects axe-core into the real WebKitGTK webview and scans every route from
  `config/navigation.ts` at desktop and mobile widths in both themes. Serious and critical
  findings fail; third-party exceptions live in `scripts/a11y-allowlist.json` with reasons.
