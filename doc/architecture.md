# Architecture

Generated from the repository structure at commit `d1eb196` (Phase 7) plus the uncommitted Phase 8
change (Android only: desktop parts removed, Android manifest and build helper, schedule alerts
after a restart, Excel report export, emulator check). Refresh when components or their relationships change.

> **Android only (PROJECT_SHEET D10).** The desktop parts inherited from the starter (tray, desktop
> capability, Windows cross-compile image, desktop WebDriver smoke and accessibility harness) were
> removed in Phase 8.

```mermaid
flowchart TB
  subgraph Frontend["Vue 3 frontend (src/) — runs in the system WebView"]
    main["main.ts<br/>await initStorage() → error handlers → Pinia → await access.init()<br/>(fails closed) → Router → mount<br/>startup failure → lib/startupError fallback screen"]
    app["App.vue<br/>layout switch (async, with load-error fallback): Bare for setup/unlock,<br/>else Desktop or Mobile; Toaster, CommandPalette, ConfirmDialog<br/>useAppLock(): redirect on lock · idle lock + touch · background lock"]
    subgraph Layouts["layouts/"]
      desktop["DesktopLayout<br/>SkipLink + SidebarProvider + AppSidebar + AppTopbar<br/>ErrorBoundary around the routed page"]
      mobile["MobileLayout<br/>SkipLink + MobileTopBar + MobileDrawer + MobileBottomNav (5 + More)<br/>ErrorBoundary around the routed page"]
      bare["BareLayout<br/>full-screen, no navigation (setup, unlock)"]
    end
    chrome["components/layout/<br/>sidebar · topbar · breadcrumbs · theme · CommandPalette · Mobile*"]
    shared["components/ shared (PageHeader, PhaseNotice, ErrorBoundary, ConfirmDialog…) · forms · charts (EChart, chartViews catalogue) · dashboard"]
    ledgerui["components/ledger/<br/>TransactionRegister: keyset pages of 200, SQL summary,<br/>@tanstack/vue-virtual on #main-content (2 columns ≥ 768 px), views, filters, bulk<br/>TransactionEditor (quick-add, transfer, splits, another currency with a live INR preview,<br/>transfer rate or amount received) · AmountPad · TransactionRow<br/>BulkEditDialog · CategorySelect · AccountDialog · RateImportDialog (preview, then import)"]
    planningui["components/planning/<br/>RuleEditor (live match count, shadow warning) · RuleApplyDialog<br/>ScheduleEditor (next dates, weekend shift, N payments) · UpcomingList<br/>PostOccurrenceDialog · OverdueBanner (in both layouts)"]
    ui["components/ui/<br/>shadcn-vue (reka-ui) primitives"]
    pages["pages/<br/>SectionPage (fallback, unused in v1.0) · settings (General, Appearance, Security, Data, About)<br/>transactions · accounts (list, :id detail + reconcile) · categories · payees (merge)<br/>import (wizard, history, undo, export)<br/>access/SetupPage (wizard: start fresh or restore) · access/UnlockPage (retry countdown)<br/>backup/BackupPage (export · restore · backups on this device) · NotFoundPage<br/>rules · schedules · settings/Notifications (schedule and budget alerts)<br/>budget (month view, assign, rollover, copy last month, monthly budget card) · reports (5 ECharts views, PNG, CSV)<br/>visualizations (10 charts incl. Sankey and the 12-month monthly budget; period, account, compare; PNG and CSV each)<br/>dashboard (the user's dashboards: switcher, edit mode, add and settings dialogs) · settings/Currency (rates, import)"]
    navcfg["config/navigation.ts<br/>Main: Dashboard · Transactions · Accounts · Budget · Reports · Visualizations<br/>More: Schedules · Rules · Categories · Payees · Import · Backup · Settings"]
    router["router/<br/>routes built from navigation + /setup, /unlock<br/>beforeEach: accessRedirect(status, path)"]
    lib["lib/<br/>export (CSV, native save) · format · echarts registry · cssColor · dates<br/>register.ts: periods, day groups, amount pad, amount parsing · accounts.ts<br/>recurrence.ts · rules.ts · budget.ts: copies of the Rust engines (shared JSON cases)"]
    stores["stores/<br/>appearance · settings · ui<br/>ledger: accounts, balances, groups, payees, tags, currencies, formatMoney (no floats)<br/>access: mirrors the Rust lock (needs-setup · locked · unlocked;<br/>inactive in a plain browser) · onLock listeners"]
    composables["composables/<br/>useConfirm · useChartTheme · usePlatform<br/>useAppInfo · useBreadcrumbs · useActiveSection · useBackDismiss · useAppLock<br/>useSwipe: menu swipe · useDashboardData: shared chart requests<br/>useBackupDuties: automatic backup after unlock (when on) · export reminder<br/>useScheduleDuties: auto-post after unlock · reset alerts on any change"]
    subgraph Services["services/"]
      storage["storage.ts<br/>appStorage: in-memory cache, ordered write-back,<br/>one-time localStorage import of settings"]
      dbsvc["db.ts<br/>typed invoke() wrappers: kv_* (settings)"]
      ledgersvc["ledger/<br/>LedgerBackend interface (types.ts)<br/>tauri.ts: 67 typed invoke() wrappers<br/>preview.ts: localStorage stand-in, labelled preview data<br/>(rules, schedules and budget through lib/rules.ts, lib/recurrence.ts, lib/budget.ts;<br/>reports, insights and rates in effect computed the same way as Rust)"]
      ratesvc["rates.ts<br/>rate_import_preview · rate_import_commit (picked CSV, Rust reads it)"]
      alertsvc["alerts.ts<br/>planAlerts(): bill due in N days, overdue, 14-day reminder at 09:00 local<br/>setAlerts(): cancel all → plugin batch (inexact, allowed while idle, ≤ 1 h window)<br/>channels Bills due · Overdue · Budget, private visibility<br/>savePlan(): alerts_save_plan → alerts-plan.json, read by the boot receiver<br/>planBudgetAlerts(): 80% and 100% once per category and month → notify (not stored, so cancelAll keeps it)"]
      money["lib/money.ts<br/>minor units ↔ text, exact rates,<br/>BigInt half-even conversion and rate division<br/>Indian grouping for INR (₹1,23,456.78), compact chart labels (L, Cr)"]
      accesssvc["access.ts<br/>8 typed access_* wrappers · NFC password normalisation<br/>error prefixes (locked · wrong password · retry later)"]
      native["native.ts<br/>dialog · fs (picked files) · os · log wrappers + platform gating<br/>withSystemDialog(): pauses the background lock<br/>pickLocation / saveLocation: picker answer (content:// URI) for Rust"]
      statementsvc["statements.ts<br/>import_preview · import_commit · import_undo · import_batch_list<br/>transaction_export · import_csv_template (picked location, Rust reads and writes the file)"]
      backupsvc["backup.ts<br/>11 typed backup_* / access_setup_restore wrappers<br/>file name, sizes, flush settings before a restore, reload after"]
      errors["errors.ts<br/>global error handlers → log + toast<br/>Locked error → unlock screen, no toast<br/>chunk-load reload once per version"]
    end
  end

  subgraph Backend["Tauri 2 / Rust backend (src-tauri/)"]
    rlib["lib.rs<br/>Builder: plugins, invoke handler, setup<br/>(open DB + Access → manage Vault)"]
    cmds["commands/<br/>app.rs: app_info<br/>access.rs: status · setup_options · setup · unlock · lock · touch<br/>· change_password · set_auto_lock (8 commands)<br/>db.rs: kv_load · kv_set · kv_remove (namespace: settings; prefs_conn, ungated)<br/>ledger.rs: meta · currency · rate · account · category · payee · tag<br/>· transaction · transfer · balance · summary · bulk update/delete<br/>· reconcile · payee merge / usual category · rate_in_effect (44 commands, Vault::conn, gated)<br/>import.rs: import_preview · import_commit · import_undo · import_batch_list<br/>· transaction_export · rate_import_preview · rate_import_commit<br/>· import_csv_template (ungated: no ledger data)<br/>(8 commands; the rest gated; files via FsExt, 20 MiB cap)<br/>planning.rs: budget · budget_view · budget_copy_last_month · budget_monthly_set · budget_monthly_history · report_run · insights_run · report_export (xlsx) · rule · schedule (24 commands, gated)<br/>· rule_preview · rule_apply (safety backup first) · schedule_upcoming<br/>· schedule_post · schedule_skip · schedule_auto_post (clock checks)<br/>backup.rs: status · list · auto · export · export_local · inspect · restore<br/>· restore_local · set_encryption · set_auto · access_setup_restore (11 commands)<br/>files opened with FsExt (content:// → fd); locations checked<br/>alerts.rs: alerts_save_plan (checked, written atomically, ungated: no ledger data)"]
    backupmod["backup/<br/>write_backup: VACUUM INTO → integrity → SHA-256 → manifest → ZIP<br/>stage: copy → decrypt if sealed → entries, limits, checksum, schema, tables, db_id<br/>restore: safety backup → Database::replace_with (rollback)<br/>crypt.rs: Argon2id → X25519 key pair; X25519 + HKDF-SHA256 + XChaCha20-Poly1305 (64 KiB STREAM)<br/>store.rs: auto (switch, keep 7) · safety (keep 3) · state.json (settings, public key)"]
    importmod["import/<br/>text.rs: encodings (UTF-8/BOM, UTF-16, Windows-1252), numbers, dates, currencies<br/>csv.rs (csv crate; template, Cuneva export layout) · ofx.rs (OFX/QFX) · qif.rs · camt.rs (quick-xml) · mt940.rs<br/>ledger.rs: preview (sure / possible duplicates, category and tag names), commit in one transaction, undo by batch<br/>rates.rs: rate CSV (list, RBI per-unit, ECB cross through EUR) → preview → commit + audit"]
    exportmod["export/<br/>one row per ledger line: CSV (RFC 4180, formula guard) · xlsx.rs (zip)<br/>JSON with nested splits · report.rs: the report view on screen as one xlsx sheet"]
    accessmod["access/<br/>Vault = Database + Access; conn() → Locked unless unlocked<br/>Access: lock state, idle expiry, retry waits (30 s → 15 min)<br/>verifier.rs: Argon2id 64 MiB/t3/p1, PHC, rehash on unlock<br/>store.rs: access.json, tmp → fsync → rename"]
    dbmod["database/<br/>Database (Mutex&lt;Connection&gt;, WAL, foreign keys)<br/>open: repair an interrupted restore → move a pre-release file aside → migrate → seed → ledger check<br/>replace_with: close → rename aside → swap in → reopen + migrate, else put back<br/>migrations.rs (PRAGMA user_version)"]
    svcmod["services/<br/>dates.rs: calendar dates, phone date checked within ±1 day of UTC<br/>recurrence.rs: k-th step from the start, month-end clamp, weekend shift, catch-up cap<br/>rules.rs: payee step → category/tag step, fill-empty or overwrite<br/>budget.rs: envelope month (carried, assigned, activity, available, To budget, rollover, unbudgeted) · monthly(): overall monthly budget, leftover carried<br/>fx.rs: RateBook, rate in effect on a date, missing rates counted"]
    repo["database/repo/<br/>one module per entity; bound parameters only<br/>transactions.rs: in_group() opens, writes and closes<br/>a split or transfer as one checked group<br/>budget.rs: month view in INR · copy last month · monthly budget (set, history)<br/>reports.rs: income/expense, spending, trends, net worth at each date's rate<br/>insights.rs: by day, payee, tag, income category, account balances (read only, account filter)<br/>currencies.rs: rate in effect (direct, inverse, cross through the base)"]
    core["money.rs: Money (i64 minor units, ±2^53−1, checked)<br/>Rate (exact decimal) · convert (half-even)<br/>ids.rs: UUIDv7 · date and month checks<br/>models/ledger.rs: typed DTOs (camelCase)"]
    migr["migrations/0001_init.sql<br/>Cuneva schema (PROJECT_SHEET §3) · ISO 4217 seed (INR base)<br/>ledger_edits + ledger_violations view + 7 integrity triggers<br/>0002_import.sql: import_ref, import_batches (5 sources), import_mappings,<br/>(date, id) register indexes<br/>0003_fx_transfers.sql: ledger_violations checks both sides of a transfer between currencies<br/>0004_monthly_budget.sql: monthly_budget (amount from a month on, 0 = off)"]
    alertplan["services/alert_plan.rs<br/>alerts-plan.json: version, generation, ≤ 64 alerts within 60 days,<br/>future only; the same text the notifications show (details only if chosen)"]
    plugins["plugins: log · os · dialog · fs · persisted-scope<br/>notification (local alerts; mobile capability only)"]
    caps["capabilities/<br/>default.json (app commands, os, dialog open/save,<br/>fs read/write/stat on picked files, no fs scope)<br/>mobile.json (android, iOS: app exit for the back button,<br/>9 notification permissions for local alerts)"]
    csp["tauri.conf.json CSP<br/>self + IPC only; object-src/frame-src none"]
    android["gen/android/<br/>Gradle project from tauri android init<br/>release signing from keystore.properties / env<br/>manifest: no Android backup; release drops INTERNET and ACCESS_LOCAL_NETWORK<br/>BootReceiver + AlertReceiver (Kotlin): alerts after a restart,<br/>shown only while the plan generation still matches"]
    buildrs["build.rs<br/>AppManifest: app commands need explicit allow-* grants"]
  end

  sqlite[("SQLite file<br/>$APPDATA/cuneva.db")]
  accessfile[("access.json (device-local)<br/>verifier · failed tries · auto-lock<br/>never in the data file or a backup")]
  ls[("localStorage<br/>cuneva:appearance (pre-paint)<br/>browser preview: settings")]
  fsys[("File system<br/>user-picked paths only")]
  backupsdir[("$APPDATA/backups/<br/>auto/ · safety/ · state.json (switches, public backup key)<br/>(app-private, deleted on uninstall)")]
  userfile[("User's .cunevabak, statements and exports<br/>content:// URI from the system picker")]

  main --> storage & errors
  errors --> native
  main --> app --> desktop & mobile & bare
  desktop & mobile --> chrome --> ui
  desktop & mobile & bare --> pages --> shared --> ui
  pages --> ledgerui --> ui
  pages --> planningui --> ui
  planningui --> stores & ledgersvc & lib
  desktop & mobile --> planningui
  composables --> alertsvc -- "plugin IPC" --> plugins
  composables --> ledgersvc
  ledgerui --> stores & ledgersvc & lib
  pages --> statementsvc -- "invoke (IPC)" --> rlib
  pages --> ratesvc -- "invoke (IPC)" --> rlib
  ratesvc --> native
  statementsvc --> native
  navcfg --> router & chrome & pages
  router --> pages
  router --> stores
  pages --> lib & composables & stores
  stores --> storage
  storage --> dbsvc
  storage -- "browser preview" --> ls
  stores -- "appearance" --> ls
  lib --> native
  dbsvc -- "invoke (IPC)" --> rlib --> cmds --> accessmod --> dbmod --> sqlite
  accessmod --> accessfile
  stores --> accesssvc -- "invoke (IPC)" --> rlib
  app --> stores
  errors --> stores
  ledgersvc -- "invoke (IPC), Tauri" --> rlib
  ledgersvc -- "browser preview" --> ls
  ledgersvc --> money
  pages --> backupsvc -- "invoke (IPC)" --> rlib
  backupsvc --> native
  cmds --> backupmod --> dbmod
  backupmod --> backupsdir
  cmds -- "FsExt open" --> userfile
  cmds --> repo --> dbmod
  cmds --> importmod --> repo
  cmds --> exportmod --> repo
  cmds --> svcmod
  repo --> svcmod
  importmod --> svcmod
  repo --> core
  migr --> dbmod
  native -- "plugin IPC" --> plugins --> fsys
  rlib --> plugins
  cmds --> alertplan
  android -. "reads alerts-plan.json at boot" .-> alertplan
  caps -. "permits" .-> cmds & plugins
  csp -. "restricts" .-> Frontend
  buildrs -. "generates allow-* permissions" .-> caps

  subgraph Tooling["Tooling"]
    bun["Bun 1.4.5<br/>install · scripts · vite · vitest · eslint · vue-tsc · tauri CLI"]
    docker["Docker toolchain image (dev)<br/>Rust · Bun · Linux libraries for clippy and cargo test"]
    buildand["scripts/build-android.ts<br/>tauri android build (release arm64 APK + AAB, or debug x86_64 APK)<br/>→ bundles:collect → checksums + manifest"]
    emu["scripts/emulator-check.ts + lib/android-devtools.ts<br/>adb + WebView DevTools in the android-emulator container:<br/>setup, IPC smoke, every route at phone and tablet size,<br/>axe-core light/dark → test-results/emulator-check/"]
    version["VERSION → package.json, tauri.conf.json, Cargo.toml, Cargo.lock, CHANGELOG<br/>scripts/version.ts (bump) · scripts/release-check.ts (tag, changelog, versionCode, bump vs commits)"]
    androidimg["Android toolchain image<br/>JDK 25 LTS · SDK 37 · NDK r30 · Rust Android targets<br/>(+ headless emulator target)"]
    collect["scripts/collect-bundles.ts<br/>APK / AAB → dist-artifacts/Cuneva_&lt;ver&gt;_&lt;abi&gt;.apk|aab"]
    manifest["scripts/release-manifest.ts<br/>name gate · SHA256SUMS.txt · release-manifest.json"]
    notes["scripts/release-notes.ts<br/>changelog groups · downloads table · compare link"]
  end
  docker --> bun
  docker --> androidimg --> buildand -- "tauri android build" --> android
  androidimg --> emu -. "debug APK" .-> android
  android -- "APK / AAB" --> collect
  collect --> manifest

  subgraph GitHub["GitHub Actions (.github/workflows/)"]
    ci["ci.yml (PR, push to master)<br/>Bun: lint · typecheck · test · build · release:check<br/>Linux: fmt · clippy · cargo test · Android debug APK"]
    tagwf["release-tag.yml (push to master changing VERSION)<br/>skip if tagged → release:check --release (bump vs commits)<br/>→ tag merge commit vX.Y.Z → call release.yml"]
    rel["release.yml (called with the tag, pushed tag, or manual dry run)<br/>validate → build Android APK + AAB<br/>→ collect + gate → checksums + manifest → notes → draft release"]
    androidwf["android-build.yml (workflow_call)<br/>setup-gradle cache · Gradle 429 retries · tauri android build<br/>debug APK (CI) or release APK + AAB (release)"]
    gcache[("GitHub Actions cache<br/>Gradle downloads, saved on master")]
    secrets[("Repository secrets<br/>Android release keystore (required for a release)<br/>optional Android debug keystore")]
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
  rel -- "tauri android build (android-build.yml)" --> collect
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
  Transactions, Accounts, Budget, Reports, Visualizations; all but the last in the phone's
  bottom bar) and More (Schedules, Rules, Categories, Payees, Import, Backup, Settings).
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
  - `inactive` lets everything through (a plain browser preview, which has no lock).

  `main.ts` reads the state from Rust (`access_status`) before the router is installed; if that
  fails, startup fails rather than opening unlocked. `useAppLock` (in `App.vue`) re-routes as soon
  as the state changes.
- **App lock (Phase 3).** Rust is the authority; the UI mirrors it.
  - `access/` holds the lock state and `access.json` (device-local, next to `cuneva.db`, never in
    the data file or a backup): an Argon2id PHC verifier (64 MiB, t=3, p=1), or `null` when the
    owner chose no password (D26: the status reports `hasPassword: false`, the app counts as
    unlocked and never locks, and `access_remove_password` / `access_change_password` remove or
    set one), the failed-try count and retry deadline, and the auto-lock settings. Writes go to
    `access.json.tmp`, are fsynced and renamed, so an interrupted password change leaves the old
    password working. An unreadable file is moved to `access.json.damaged-<ms>` and setup runs
    again (the data stays).
  - `Vault` (the only managed state) pairs the database with the lock. `conn()` returns `Locked`
    unless unlocked, so every ledger and planning command is gated. `prefs_conn()` serves the
    `settings` key-value commands, which the lock screens need; `setup_conn()` works only before
    setup. Source-check tests keep data commands off the ungated connections.
  - The app always starts locked. From the 5th wrong password each try waits 30 s, doubling to
    15 min; the wait is saved, so a restart does not reset it. Rust expires an idle session on its
    own (wall clock), which also covers a webview that was suspended.
  - The UI locks after the idle time (checked every 10 s), reports activity at most every 20 s
    (`access_touch`), and locks after the background grace period, rechecked on return because
    timers may not run in the background. `withSystemDialog()` in `native.ts` pauses the
    background lock while a file picker is open. A `Locked` error from any command moves the app
    to the unlock screen instead of showing a toast.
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
    and assets, liabilities and net per currency. Budget, reports and the dashboard convert to INR
    at the rate in effect on each date; amounts with no rate are left out and counted (D23).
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
  - There is no desktop capability; `mobile.json` adds the back button and the local alerts.
- **Exports** (`lib/export.ts`) use the native save dialog plus `fs` in the Tauri app, and a
  browser download otherwise.
- **Security.**
  - **CSP:** `default-src`, `script-src` and `base-uri` are `'self'`; `connect-src` allows only the
    IPC bridge; `object-src` and `frame-src` are `'none'`. No remote origin appears in any
    directive, and a test enforces it.
  - **CSV export:** fields are escaped per RFC 4180, and formula-like values are prefixed.
  - **Android:** no Android backup or device-to-device copy of the app's data; release builds
    have no `INTERNET` permission.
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
- **Emulator check.** `scripts/emulator-check.ts` drives the debug APK on the emulator through
  adb and the WebView DevTools socket, injects axe-core into the real Android WebView and scans
  the setup and unlock screens and every route from `config/navigation.ts` (plus one record page
  per section with `/:id` pages, such as `/accounts/:id`) at phone and tablet size in both themes. Serious and critical
  findings fail; third-party exceptions live in `scripts/a11y-allowlist.json` with reasons.
- **Backup and restore (Phase 4).** A `.cunevabak` is a ZIP with `manifest.json` (format,
  versions, `db_id`, time, platform, SHA-256) and `data.sqlite` (a `VACUUM INTO` snapshot).
  - The system picker's answer (a `content://` URI on Android) is passed to Rust, which opens it
    through the fs plugin; `check_location` refuses anything else, so a command can never read or
    overwrite the app's own files. The picker runs inside `withSystemDialog`, so the background
    lock waits.
  - A restore stages and validates the file in `backups/work-<id>/` (same file system as the
    data), makes a safety backup when there is data, then `Database::replace_with` swaps the file
    under the connection lock and reopens it; any failure puts the old file back.
  - Fresh install (`access_setup_restore`): allowed only while setup is needed; the new password is
    checked first and created after the data is in place. Existing install (`backup_restore`):
    `Access::confirm_password` asks for the current password again, counting wrong tries.
  - **Encryption** (`backup/crypt.rs`): a backup password set once becomes, through Argon2id, an
    X25519 key pair; `state.json` keeps only the public key, salt and cost. Every backup (export,
    automatic, safety) is sealed to that key while the switch is on, so the app never needs the
    password to back up and cannot open its own backups. Opening needs the password: the header's
    public key tells a wrong password (`wrong backup password:`) from damage, and a missing one is
    `backup password needed:`, which the UI turns into a password field. Unencrypted files keep
    the plain format; exports wait until the user has chosen one or the other.
  - After a restore the UI flushes pending settings first, then reloads so every store reads the
    restored file. `useBackupDuties` makes the daily automatic backup after unlock (Rust skips it
    unless the switch is on) and shows the export reminder once per start, but not right after a
    restore, whose message it would cover.
- **Register and ledger UI (Phase 5).** `stores/ledger.ts` caches accounts, balances, category
  groups, payees, tags and currencies; `changed()` reloads them and bumps `revision`, which every
  register watches.
  - `TransactionRegister` builds a filter (views, search with a 150 ms pause, filters), asks Rust
    for one keyset page of 200 (`before = {date, id}`) and the totals (`transaction_summary`) in
    parallel, and loads the next page near the end. The rows are grouped by day into lines (two
    cards per line at 768 px and wider) and drawn by `@tanstack/vue-virtual` on the layout's
    `#main-content` scroller. A refresh keeps the current rows on screen.
  - The register queries are covered by the `(date, id)` and `(account_id, date, id)` indexes
    from migration 0002; an `EXPLAIN QUERY PLAN` test keeps them free of temporary sorts.
  - Every write path (create, update, bulk update and delete, reconcile, payee merge, import,
    undo) changes split and transfer rows through `in_group`/`in_groups`, so the integrity
    triggers and the `ledger_violations` check run on each.
  - In a plain browser the preview backend (`services/ledger/preview.ts`, localStorage) is used and
    labelled as preview data; import and export need the app.
- **Statement import and export (Phase 5).** The picker's `content://` URI goes to Rust; the file
  is read there (20 MiB cap) and never crosses the IPC bridge.
  - `import/text.rs` decodes the bytes and reads numbers, dates and currencies; the format module
    (`csv`, `ofx`, `qif`, `camt`, `mt940`) turns them into rows with a reason for each skipped
    line. Everything detected comes back in the preview and can be overridden through
    `ImportOptions`.
  - `import/ledger.rs` marks sure duplicates (same `import_ref`) and possible ones (same amount
    within ±3 days), saves the CSV mapping per account, writes the chosen rows and the batch in one
    SQL transaction, and undoes a batch (asking again when rows are reconciled).
  - CSV files can also give a category (matched by `Group: Category` or a name used by one group
    only), tags and a cleared state. The file's category and tags come first; rules fill only what
    is empty. Names Cuneva does not have are listed in the preview and left off.
  - `import_csv_template` saves a CSV template (`csv::TEMPLATE_HEADER` plus two example rows that
    are never imported). A file in the layout of Cuneva's own CSV export is mapped completely: rows
    for other accounts, transfers and split parts are skipped, and the transaction ID becomes the
    reference, so the same file imported twice adds nothing.
  - `export/` writes CSV, XLSX or JSON for the register's filter to the place the user picked, and
    records an `export` entry in the audit log.
- **Visualizations.** `pages/visualizations/VisualizationsPage.vue` (lazy-loaded) asks
  `insights_run` for one period and all accounts or one, plus the period before when comparing
  and the last four months for the month-to-date line.
  - `database/repo/insights.rs` uses the report's rules for income and spending (split parts,
    refunds taken off, transfers left out, each amount at its own date's rate, missing rates
    counted) and returns them by day, category, payee and tag, plus each account's balance at
    every month end. It only reads, with bound parameters; the account filter is applied in Rust.
  - `lib/insights.ts` turns that into chart data: the Sankey (income categories → Income →
    spending groups or categories, with "Left over" or "Overspent" so both sides add up), the
    group treemap, weekday averages and month-to-date totals. Long lists keep the largest and
    fold the rest into "Everything else"; each chart's CSV has every row.
  - `components/charts/ChartCard.vue` draws a chart only once it scrolls near the screen. The
    Sankey module is registered in `chartViews.ts`, so it stays out of the shared chart setup.
- **Chart catalogue.** `config/charts.ts` lists all 15 charts (title, filters, data source, default
  width) and loads no charting code. `components/charts/chartViews.ts` turns the data into what
  `ChartCard` needs: option, spoken label, CSV and empty state. Visualizations, Reports and
  dashboards all draw through it. `__tests__/chart-exports.test.ts` pins every option and CSV.
- **Dashboards (D28).** `lib/dashboards.ts` has the item types, limits, layout and the reading of
  saved values (unknown items left out, default when nothing is readable); `stores/dashboards.ts`
  keeps them in the `settings` table and writes nothing until the user changes something.
  - `DashboardBoard.vue` lays items out in one column, or two from 768 px. A half-width item that
    would sit alone fills its row. Charts are a lazy chunk, so the first screen has no ECharts.
  - `useDashboardData.ts` shares one request between items with the same period and account while
    the page is open, and starts afresh on every ledger change. A chart loads near the screen.
- **Menu swipe.** `useSwipe.ts` listens for touches in `MobileLayout`: a quick, mostly horizontal
  swipe opens the drawer. Fields, sliders, sideways scrollers and open dialogs are left alone, and
  Android's edge Back gesture cancels the touch.
