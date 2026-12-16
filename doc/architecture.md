# Architecture

Generated from the repository structure at commit `57cd1f2` (Phase 1) plus the uncommitted Phase 2
change (data core). Refresh when components or their relationships change.

```mermaid
flowchart TB
  subgraph Frontend["Vue 3 frontend (src/) — runs in the system WebView"]
    main["main.ts<br/>await initStorage() → error handlers → Pinia + Router → mount<br/>startup failure → lib/startupError fallback screen"]
    app["App.vue<br/>layout switch (async, with load-error fallback): Bare for setup/unlock,<br/>else Desktop or Mobile; Toaster, CommandPalette, ConfirmDialog"]
    subgraph Layouts["layouts/"]
      desktop["DesktopLayout<br/>SkipLink + SidebarProvider + AppSidebar + AppTopbar<br/>ErrorBoundary around the routed page"]
      mobile["MobileLayout<br/>SkipLink + MobileTopBar + MobileDrawer + MobileBottomNav (5 + More)<br/>ErrorBoundary around the routed page"]
      bare["BareLayout<br/>full-screen, no navigation (setup, unlock)"]
    end
    chrome["components/layout/<br/>sidebar · topbar · breadcrumbs · theme · CommandPalette · Mobile*"]
    shared["components/ shared (PageHeader, PhaseNotice, ErrorBoundary…) · forms · charts (EChart)"]
    ui["components/ui/<br/>shadcn-vue (reka-ui) primitives"]
    pages["pages/<br/>SectionPage (Coming in Phase N) · settings (General, Appearance, About)<br/>access/SetupPage · access/UnlockPage · NotFoundPage"]
    navcfg["config/navigation.ts<br/>Main: Dashboard · Transactions · Accounts · Budget · Reports<br/>More: Schedules · Rules · Categories · Payees · Import · Backup · Settings"]
    router["router/<br/>routes built from navigation + /setup, /unlock<br/>beforeEach: accessRedirect(status, path)"]
    lib["lib/<br/>export (CSV, native save) · format · echarts registry · cssColor · dates"]
    stores["stores/<br/>appearance · settings · access (status: inactive until Phase 3) · ui"]
    composables["composables/<br/>useNativeAction · useConfirm · useChartTheme · usePlatform<br/>useAppInfo · useBreadcrumbs · useActiveSection · useBackDismiss"]
    subgraph Services["services/"]
      storage["storage.ts<br/>appStorage: in-memory cache, ordered write-back,<br/>one-time localStorage import of settings"]
      dbsvc["db.ts<br/>typed invoke() wrappers: kv_* (settings), tray_*"]
      ledgersvc["ledger/<br/>LedgerBackend interface (types.ts)<br/>tauri.ts: 48 typed invoke() wrappers<br/>preview.ts: localStorage stand-in, labelled preview data"]
      money["lib/money.ts<br/>minor units ↔ text, exact rates,<br/>BigInt half-even conversion"]
      native["native.ts<br/>dialog · fs (picked files) · os · log wrappers + platform gating"]
      errors["errors.ts<br/>global error handlers → log + toast<br/>chunk-load reload once per version"]
    end
  end

  subgraph Backend["Tauri 2 / Rust backend (src-tauri/)"]
    rlib["lib.rs<br/>Builder: plugins, invoke handler, setup<br/>(open DB, tray on desktop)"]
    cmds["commands/<br/>app.rs: app_info<br/>db.rs: kv_load · kv_set · kv_remove (namespace: settings)<br/>ledger.rs: meta · currency · rate · account · category · payee · tag<br/>· transaction · transfer · balance (37 commands)<br/>planning.rs: budget · rule · schedule (11 commands)<br/>system.rs: tray_available · tray_menu_action (debug only)"]
    dbmod["database/<br/>Database (Mutex&lt;Connection&gt;, WAL, foreign keys)<br/>open: move a pre-release file aside → migrate → first-run seed → ledger check<br/>migrations.rs (PRAGMA user_version)"]
    repo["database/repo/<br/>one module per entity; bound parameters only<br/>transactions.rs: in_group() opens, writes and closes<br/>a split or transfer as one checked group"]
    core["money.rs: Money (i64 minor units, ±2^53−1, checked)<br/>Rate (exact decimal) · convert (half-even)<br/>ids.rs: UUIDv7 · date and month checks<br/>models/ledger.rs: typed DTOs (camelCase)"]
    migr["migrations/0001_init.sql<br/>Cuneva schema (PROJECT_SHEET §3) · ISO 4217 seed (INR base)<br/>ledger_edits + ledger_violations view + 7 integrity triggers"]
    tray["tray.rs (cfg desktop)<br/>Show / Hide / Quit"]
    plugins["plugins: log · os · dialog · fs · persisted-scope<br/>notification (registered, no permission until Phase 6)"]
    caps["capabilities/<br/>default.json (all platforms: app commands, os, dialog open/save,<br/>fs read/write/stat on picked files, no fs scope)<br/>desktop.json (windows, macOS, linux: debug tray action)<br/>mobile.json (android, iOS: app exit for the back button)"]
    csp["tauri.conf.json CSP<br/>self + IPC only; object-src/frame-src none"]
    android["gen/android/<br/>Gradle project from tauri android init<br/>release signing from keystore.properties / env"]
    buildrs["build.rs<br/>AppManifest: app commands need explicit allow-* grants"]
  end

  sqlite[("SQLite file<br/>$APPDATA/cuneva.db")]
  ls[("localStorage<br/>cuneva:appearance (pre-paint)<br/>browser preview: settings")]
  fsys[("File system<br/>user-picked paths only")]

  main --> storage & errors
  errors --> native
  main --> app --> desktop & mobile & bare
  desktop & mobile --> chrome --> ui
  desktop & mobile & bare --> pages --> shared --> ui
  navcfg --> router & chrome & pages
  router --> pages
  router --> stores
  pages --> lib & composables & stores
  stores --> storage
  storage --> dbsvc
  storage -- "browser preview" --> ls
  stores -- "appearance" --> ls
  lib --> native
  dbsvc -- "invoke (IPC)" --> rlib --> cmds --> dbmod --> sqlite
  ledgersvc -- "invoke (IPC), Tauri" --> rlib
  ledgersvc -- "browser preview" --> ls
  ledgersvc --> money
  cmds --> repo --> dbmod
  repo --> core
  migr --> dbmod
  native -- "plugin IPC" --> plugins --> fsys
  rlib --> tray & plugins
  caps -. "permits" .-> cmds & plugins
  csp -. "restricts" .-> Frontend
  buildrs -. "generates allow-* permissions" .-> caps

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

- **Navigation config** (`src/config/navigation.ts`) defines two groups: Main (Dashboard,
  Transactions, Accounts, Budget, Reports) and More (Schedules, Rules, Categories, Payees, Import,
  Backup, Settings).
  - The router, sidebar, mobile drawer, bottom bar, breadcrumbs and command palette all derive
    from it.
  - Each section carries the phase that delivers it. Until then the generic `SectionPage` shows a
    "Coming in Phase N" notice (`role="status"`) and the planned features.
  - The Android bottom bar shows the five Main sections and a More button that opens the drawer.
- **App lock routing.** `/setup` and `/unlock` render in `BareLayout`, without navigation. A
  `router.beforeEach` guard calls the pure `accessRedirect(status, path)` from `stores/access.ts`:
  - `needs-setup` sends everything to `/setup`;
  - `locked` sends everything to `/unlock`;
  - `unlocked` sends `/setup` and `/unlock` to the dashboard;
  - `inactive` lets everything through.

  The status is `inactive` until the Rust access module arrives in Phase 3.
- **Persistence.** `services/storage.ts` provides `appStorage`, the storage object behind the
  settings store (`cuneva:settings`).
  - **In the Tauri app:** `initStorage()` loads the SQLite `settings` table into memory before the
    app mounts, so reads stay synchronous. Writes are coalesced per key and sent to Rust in order.
    On first launch, settings from earlier localStorage-only versions are imported once. If SQLite
    fails, the app falls back to localStorage and logs the error.
  - **In a browser:** the same keys use localStorage.
  - **Appearance** always stays in localStorage, because `index.html` reads it before first paint.
- **Database** (`src-tauri/src/database`). One connection runs behind a mutex, with WAL,
  foreign keys and a busy timeout.
  - **Migrations:** numbered `.sql` files are compiled in and tracked by `PRAGMA user_version`.
    Each runs in its own transaction, and a schema newer than the build is refused.
    `0001_init.sql` is the Cuneva data model (PROJECT_SHEET §3) and seeds the ISO 4217
    currencies with INR as the enabled base currency.
  - **Opening a file:** a pre-release (Phase 1) development file is renamed to
    `cuneva.db.phase1-<time>` and a new one is created. A new file gets its `meta` row (`db_id`,
    platform) and the default categories in one transaction. Every open logs any ledger
    violation found.
  - **Repository functions** (`database/repo/*`): every value is bound as a parameter; SQL text
    comes only from fixed strings. Multi-row writes run in one transaction. Names are trimmed and
    length-checked; constraint failures become `AppError::Conflict` with a plain message.
  - **Ledger integrity, enforced by SQLite.** Splits and transfers are written as a *group*: the
    group id goes into `ledger_edits` (open), the rows are written, and deleting the id (close)
    fires a trigger that refuses an unbalanced group. The `ledger_violations` view names each
    problem: split parts that do not sum to the parent, fewer than two parts, parts on another
    account or date, a transfer that is not exactly two sides in two accounts, sides that do not
    match (same-currency amounts, direction, date), or a category on a transfer between two
    on-budget accounts. Rows of a closed group cannot be changed. Rust checks the same rules
    first for readable messages and checks the rate on transfers between currencies.
  - **Money:** amounts are `Money` (integer minor units, ±(2^53−1), checked arithmetic), so they
    are exact as JSON numbers. Rates are exact decimal strings; conversion rounds half-even.
    `src/lib/money.ts` mirrors this in the frontend with BigInt.
  - **Balances** count a split once (its parent row): balance and cleared balance per account,
    and assets, liabilities and net per currency. Conversion to INR arrives in Phase 7.
- **Ledger service** (`src/services/ledger`). `ledgerBackend()` returns `tauriLedger` (IPC) in the
  app and `previewLedger` (localStorage, key `cuneva:preview-ledger:v1`) in a plain browser. The
  preview keeps the same shapes and main rules but is labelled preview data and is never the
  source of truth.
- **Commands** are `async` where they touch the database (they run off the main thread) and
  return `AppError`, which is serialised as a plain message.
- **Native APIs** (`services/native.ts`) wrap the dialog, fs, os and log plugins. Every call either
  works or throws `UnsupportedError` with a reason, so the browser preview degrades gracefully.
- **Permissions (local-only, least privilege).**
  - `build.rs` declares an app manifest, so every app command needs an explicit `allow-*` grant.
  - `default.json` grants explicit plugin permissions (no plugin-wide defaults except `core` and
    `log`). There is no fs scope: files are reached only through an open or save dialog, which adds
    the picked path to the scope, and `persisted-scope` remembers it.
  - No shell, HTTP, clipboard, notification, global-shortcut or window-control permission is
    granted. Tests in `src/__tests__/phase3.test.ts` enforce this.
  - `desktop.json` (Windows, macOS, Linux only) grants the debug tray action.
- **Exports** (`lib/export.ts`) use the native save dialog plus `fs` in the Tauri app, and a
  browser download otherwise.
- **Security.**
  - **CSP:** `default-src`, `script-src` and `base-uri` are `'self'`; `connect-src` allows only the
    IPC bridge; `object-src` and `frame-src` are `'none'`. No remote origin appears in any
    directive, and a test enforces it.
  - **CSV export:** fields are escaped per RFC 4180, and formula-like values are prefixed.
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
