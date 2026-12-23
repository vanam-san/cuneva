# Technical log

Derived from `git log` of `vanam-san/cuneva`. **History boundary:** the first commit is
`59281df`, which imports the files of
[tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter) at
`01c556dde656e6de5bfedbe784613b68c8719571` (v1.1.0) without that project's history. The starter's
own history is in its repository.

## 59281df5ffb839aa7fff14edc97dba47e71ce449 — chore: import tauri-vue-starter v1.1.0 as the project baseline

- **Date:** 2026-12-15 20:55:17 +0530
- **Scope:** 627 files added (`A`), +28,987 lines.
- **Changed paths (grouped):** the whole starter tree: `src/**` (Vue 3 frontend, showcase pages,
  tests), `src-tauri/**` (Rust backend, migrations, capabilities, generated Android project),
  `scripts/**`, `docker/**`, `.github/**`, `doc/**`, `docs/screenshots/**` and the root config
  and community files.
- **Description:** Unmodified baseline. Every check passed on it in Docker before any change:
  lint, typecheck, Vitest (8 files), build, `cargo fmt --check`, clippy `-D warnings`,
  `cargo test` (16 tests).

## 4d19db38798b4408e3bde983195f5b29b2907823 — docs: add Cuneva project sheet, development phases and README

- **Date:** 2026-12-15 21:00:33 +0530
- **Scope:** 3 files, +518 / −438.
- **Changed paths:** `A DEVELOPMENT_PHASES.md`, `M PROJECT_SHEET.md`, `M README.md`.
- **Description:** Replaces the starter's showcase scope with the approved Cuneva project sheet:
  - local-only expense tracker for Windows, Linux and Android;
  - portable `.cunevabak` backups, with the admin password reset by restore on a fresh install;
  - INR with manual exchange rates;
  - name check.

  Adds the ten-phase plan, and a README that explains the name's origin in cuneiform
  record-keeping.

## 4303e228234c0537076fdd537a735304bcb7912a — chore: rename to Cuneva, set version 0.1.0 and add Windows cross-compile toolchain

- **Date:** 2026-12-16 07:37:43 +0530
- **Scope:** 66 files, +377 / −870:
  - 64 modified (`M`);
  - 1 renamed (`R` `src-tauri/gen/android/app/src/main/java/dev/uitemplate/tauri/MainActivity.kt` →
    `…/java/dev/vanam/cuneva/MainActivity.kt`);
  - 1 added (`A` `docker/windows-cross.Dockerfile`).
- **Changed paths (grouped):**
  - `M` identity: `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`,
    `src-tauri/tauri.conf.json`, `VERSION`, `LICENSE`, `CHANGELOG.md`, `index.html`
  - `M` Android: `app/build.gradle.kts`, `AndroidManifest.xml`, `res/values{,-night}/*.xml`,
    plus the `MainActivity.kt` move above
  - `M` frontend and backend name strings: storage-key prefixes (`cuneva:`), `cuneva.db`, sidebar,
    mobile drawer and top-bar titles, About description,
    page titles, About information
  - `M` scripts and tests: bundle names, crate name in `version-sources.ts`, Phase 2–6 tests
  - `M` tooling: `compose.yaml` (project `cuneva`, `windows-cross` service, `cargo-target-windows`
    and `xwin-cache` volumes), `scripts/docker.ps1` (`-Windows` switch),
    `docker/*.Dockerfile` base image names; `A docker/windows-cross.Dockerfile`
  - `M` docs: `AGENTS.md`, `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, `.github/**`, `doc/**`,
    `PROJECT_SHEET.md` and `DEVELOPMENT_PHASES.md` (status and Phase 0 results)
- **Description:**
  - Renames the product to Cuneva throughout: app ID `dev.vanam.cuneva`, crate `cuneva` and lib
    `cuneva_lib`, release prefix `Cuneva_`, Docker images `cuneva-*`.
  - Sets version 0.1.0 and Tauri category Finance.
  - Keeps the starter's copyright notice in `LICENSE`, as MIT requires, and starts a fresh
    changelog.
  - Adds a Docker image that cross-compiles the Windows NSIS installer (NSIS 3.11, clang/lld
    19.1.7, cargo-xwin 0.19.2).
  - One test case was adapted: the "raw name with spaces is rejected" check now uses
    `Cuneva 1.0.0_x64-setup.exe`, because the renamed `Cuneva_1.0.0_x64-setup.exe` is a valid
    name.

## 57cd1f2f0944ee1126b54647e010adeb2229ad5d — feat(shell): replace the starter showcase with the Cuneva app shell

- **Date:** 2026-12-16 07:59:36 +0530
- **Scope:** 126 files (71 `D`, 51 `M`, 4 `A`), +777 / −9,263 lines.
- **Changed paths (grouped):**
  - `D` showcase pages: `src/pages/{auth,calendar,charts,chat,components,dashboard,editors,files,forms,kanban,maps,media,native,tables}/**`,
    `src/pages/settings/{Database,Developer,Language,Notification,Storage}Settings.vue`
  - `D` showcase code: `src/components/{dashboard,editors,files,native,showcase}/**`,
    `src/components/charts/ChartControls.vue`, `src/components/ui/chart/**`,
    `src/components/layout/{UserMenu,NotificationCenter}.vue`, `src/components/shared/DemoBadge.vue`,
    `src/data/**`, `src/lib/{demoData,markdown,random,worldMap}.ts`, `src/config/demo.ts`,
    `src/types/editors.ts`, `src/stores/{session,notifications}.ts`,
    `src/composables/usePersistentState.ts`, `src/__tests__/phase2.test.ts`, `src-tauri/src/database/seed.rs`
  - `A` shell: `src/stores/access.ts`, `src/layouts/BareLayout.vue`, `src/pages/access/{Setup,Unlock}Page.vue`
  - `M` navigation and pages: `src/config/{navigation,settings}.ts`, `src/router/*`, `src/App.vue`,
    `src/pages/SectionPage.vue`, `src/pages/settings/{Settings,General,About}*.vue`,
    `src/components/shared/PhaseNotice.vue`, `src/components/layout/*`
  - `M` services: `src/services/{db,native,storage}.ts`
  - `M` backend: `src-tauri/src/{lib.rs,commands/*,database/*,models/mod.rs}`, `src-tauri/build.rs`,
    `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/capabilities/{default,desktop}.json`,
    `src-tauri/tauri.conf.json`
  - `M` dependencies: `package.json`, `bun.lock`
  - `M` tests and scripts: `src/__tests__/{navigation,phase3,phase6,time}.test.ts`,
    `scripts/{a11y-check.ts,a11y-allowlist.json,smoke-native.ts}`
  - `M` docs: `doc/**`, `CHANGELOG.md`, `CONTRIBUTING.md`, `PROJECT_SHEET.md`, `DEVELOPMENT_PHASES.md`
- **Description:**
  - Removes every showcase page, its demo data and the demo authentication. Removes 34 npm
    packages (FullCalendar, Leaflet, Tiptap, CodeMirror, world-atlas, unovis and others) and two
    Rust plugins (clipboard-manager, global-shortcut). `Cargo.lock` goes from 505 to 453 packages.
  - New navigation: Dashboard, Transactions, Accounts, Budget, Reports, then More (Schedules,
    Rules, Categories, Payees, Import, Backup, Settings). Each section not built yet shows a
    "Coming in Phase N" state. Settings keeps General, Appearance and About, and lists Currency,
    Security, Data and Notifications for later phases.
  - Adds `/setup` and `/unlock`, full-screen, and a router guard driven by
    `accessRedirect(status, path)`. The status stays `inactive` until Phase 3.
  - Narrows the backend to `app_info`, `kv_*` (settings only) and the tray commands. The demo seed
    no longer runs. The `0001_init.sql` schema is unchanged; Phase 2 replaces it.
  - CSP: removes the OpenStreetMap and asset origins, and adds `object-src 'none'`,
    `frame-src 'none'`, `base-uri 'self'` and `form-action 'self'`. Capabilities: removes
    clipboard, notification, global-shortcut, window-control and directory-listing permissions,
    and the `$APPDATA/sandbox` fs scope.

## 8265b16c3798b123711c5ff3cef0b02da290bf56 — feat(data): add the ledger data core with database-enforced integrity

- **Date:** 2026-12-16 08:33:06 +0530
- **Scope:** 88 files, +7,982 / −57 (reconciled from Git; the entry below was written from the
  working tree before the commit).

- **Changed paths (grouped):**
  - `M` schema: `src-tauri/migrations/0001_init.sql` (rewritten; nothing was released with the
    starter schema)
  - `A` Rust core: `src-tauri/src/{money,ids}.rs`, `src-tauri/src/models/ledger.rs`,
    `src-tauri/src/commands/{ledger,planning}.rs`,
    `src-tauri/src/database/repo/{accounts,balances,budget,categories,currencies,meta,payees,rules,schedules,tags,transactions}.rs`
  - `R` `src-tauri/src/database/repo.rs` → `src-tauri/src/database/repo/mod.rs` (shared helpers added)
  - `M` Rust wiring: `src-tauri/src/{lib.rs,error.rs,models/mod.rs,commands/mod.rs}`,
    `src-tauri/src/database/{mod,migrations}.rs`, `src-tauri/build.rs`,
    `src-tauri/capabilities/default.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`
  - `A` generated: `src-tauri/permissions/autogenerated/*.toml` for the 48 new commands
    (written by `tauri-build`)
  - `A` frontend: `src/lib/money.ts`, `src/services/ledger/{index,types,tauri,preview}.ts`,
    `src/__tests__/ledger.test.ts`
  - `M` scripts: `scripts/smoke-native.ts` (ledger checks; not run in this phase)
  - `M` docs: `doc/{architecture,tech-stack,technical-log}.md`, `DEVELOPMENT_PHASES.md`,
    `PROJECT_SHEET.md`
- **Description:**
  - Migration 0001 now holds the Cuneva data model: `meta`, `settings`, `currencies` (ISO 4217,
    INR base), `exchange_rates`, `accounts`, `category_groups`, `categories`, `payees`, `tags`,
    `transaction_tags`, `transactions`, `budget_months`, `rules`, `schedules`, `import_batches`,
    `audit_log`, plus `ledger_edits`, the `ledger_violations` view and seven triggers. The
    starter tables (`demo_state`, `notes`, `activity_log`) are gone.
  - Ledger integrity is enforced by the database: splits and transfers are written as groups
    that are checked when closed, and their rows are frozen while closed.
  - `Money` (i64 minor units, ±(2^53−1), checked), exact `Rate` strings and half-even conversion
    across 0-, 2- and 3-decimal currencies. UUIDv7 IDs via the `uuid` crate.
  - 48 typed commands for the data file, currencies and rates, accounts, categories, payees, tags,
    transactions, transfers, balances, budget amounts, rules and schedules; each is declared in
    `build.rs` and granted once in `default.json`.
  - First open of a new file writes `meta` and the default categories. A Phase 1 development file
    is moved aside instead of being migrated.
  - Frontend: a `LedgerBackend` interface with an IPC implementation and a localStorage preview
    implementation, and `lib/money.ts`.

## 8e7b3fff2d6e02389e6d7a680f642b3714fd15c5 — feat(access): add the admin password lock and first-run setup

- **Date:** 2026-12-16 20:21:14 +0530
- **Scope:** 52 files (17 `A`, 35 `M`), +3,040 / −222.

- **Changed paths (grouped):**
  - `M` scope documents (Android only, decisions D8–D11): `PROJECT_SHEET.md`,
    `DEVELOPMENT_PHASES.md`, `AGENTS.md`, `README.md`, `CONTRIBUTING.md`, `SECURITY.md`,
    `CHANGELOG.md`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/ISSUE_TEMPLATE/{bug_report,feature_request}.yml`,
    `doc/development.md`
  - `A` Rust access module: `src-tauri/src/access/{mod,verifier,store}.rs`,
    `src-tauri/src/commands/access.rs`
  - `M` Rust wiring: `src-tauri/src/{lib.rs,error.rs}`, `src-tauri/src/commands/{mod,db,ledger,planning}.rs`,
    `src-tauri/src/database/repo/meta.rs`, `src-tauri/build.rs`,
    `src-tauri/capabilities/default.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`
  - `A` generated: `src-tauri/permissions/autogenerated/access_*.toml` (8 commands, written by
    `tauri-build`)
  - `A` frontend: `src/services/access.ts`, `src/composables/useAppLock.ts`,
    `src/components/shared/PasswordInput.vue`, `src/pages/settings/SecuritySettings.vue`,
    `src/__tests__/access.test.ts`
  - `M` frontend: `src/{main.ts,App.vue}`, `src/stores/access.ts`, `src/services/{errors,native}.ts`,
    `src/pages/access/{SetupPage,UnlockPage}.vue`, `src/pages/settings/SettingsPage.vue`,
    `src/config/navigation.ts`, `src/__tests__/navigation.test.ts`
  - `M` docs: `doc/{architecture,tech-stack,technical-log}.md`
- **Description:**
  - Scope: Cuneva targets Android only. Windows and Linux leave the product; their build setup
    stays in the tree until Phase 8 removes it.
  - `access.json` (device-local, never in the data file or a backup) holds an Argon2id verifier
    (64 MiB, t=3, p=1, PHC string), the failed-try count with the retry deadline, and the
    auto-lock settings. Every write is temporary file → fsync → rename; a leftover temporary file
    is removed at start, and an unreadable file is moved aside so setup runs again.
  - `Vault` replaces the managed `Database`: `conn()` refuses with `Locked` unless unlocked, so
    all 48 data commands are gated without changing their bodies. `prefs_conn()` serves only the
    `settings` key-value commands; `setup_conn()` works only before setup.
  - Retry waits from the 5th wrong password (30 s, doubling, at most 15 min), kept across
    restarts. Idle auto-lock is enforced in Rust as well as in the UI.
  - Eight commands: status, setup options, setup, unlock, lock, touch, change password, set
    auto-lock. Setup and password changes are recorded in `audit_log`.
  - UI: setup wizard (create or restore, restore disabled until Phase 4; base currency; password
    twice), unlock screen with a retry countdown, Settings → Security (auto-lock, background lock,
    change password, lock now). The store reads the lock state before the first navigation and
    fails closed. The background lock is paused while a system file picker is open.

## c9c1853d38911da10ebb94f4b369f083d851a96e — feat(backup): add portable backup and restore with optional encryption

- **Date:** 2026-12-17 07:40:13 +0530
- **Scope:** 47 files, +5,034 / −54.

- **Changed paths (grouped):**
  - `A` Rust backup module: `src-tauri/src/backup/{mod,store,crypt}.rs`, `src-tauri/src/commands/backup.rs`
  - `A` golden fixtures: `src-tauri/tests/fixtures/golden-v1.cunevabak`,
    `src-tauri/tests/fixtures/golden-v1-encrypted.cunevabak`
  - `M` Rust wiring: `src-tauri/src/{lib.rs,commands/mod.rs}`, `src-tauri/src/database/mod.rs`
    (restore swap, interrupted-restore repair), `src-tauri/src/access/mod.rs` (`confirm_password`,
    setup checks), `src-tauri/src/access/verifier.rs` (raw Argon2id key derivation),
    `src-tauri/src/error.rs` (backup password errors), `src-tauri/build.rs`, `src-tauri/capabilities/default.json`,
    `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`
  - `A` generated: `src-tauri/permissions/autogenerated/{backup_*,access_setup_restore}.toml`
    (11 commands, written by `tauri-build`)
  - `A` frontend: `src/services/backup.ts`, `src/composables/useBackupDuties.ts`,
    `src/pages/backup/BackupPage.vue`, `src/__tests__/backup.test.ts`
  - `M` frontend: `src/App.vue`, `src/stores/access.ts`, `src/services/native.ts`,
    `src/router/pages.ts`, `src/services/access.ts`, `src/pages/access/{SetupPage,UnlockPage}.vue`,
    `src/__tests__/access.test.ts`
  - `M` docs: `DEVELOPMENT_PHASES.md`, `PROJECT_SHEET.md` (§5 encryption, §6, D5, D8),
    `CHANGELOG.md`, `README.md`, `SECURITY.md`, `doc/{architecture,tech-stack,technical-log}.md`
- **Description:**
  - Export: `VACUUM INTO` snapshot, integrity check, SHA-256, manifest, ZIP with exactly two
    entries; written locally, then copied to the picked location.
  - Restore: stage and validate (format, entries, size limits, checksum, integrity, tables,
    schema, `db_id`), safety backup, atomic swap with rollback; an interrupted swap is repaired
    at the next start.
  - Fresh-install restore sets a new admin password; an existing install needs the current one.
  - Optional encryption: a backup password set once becomes an X25519 key pair through Argon2id;
    only the public key is stored; each file is sealed with X25519, HKDF-SHA256 and
    XChaCha20-Poly1305 in 64 KiB chunks. A switch turns it off (after a one-time acknowledgement)
    and on again.
  - Automatic backups after unlock behind a switch, off by default (keep 7), safety backups (keep
    3), export reminder after 30 days.
  - "Not a backup" errors show one plain sentence; the detail goes to the log.
  - Files from the system picker are opened in Rust through the fs plugin; other locations are
    refused.
  - Checks: Vitest 10 files / 289 tests, `cargo test` 107 (2 ignored fixture generators).
    Emulator: encrypted run 46/46 and unencrypted run 44/44 on the final debug APK.

## fb9f4a30c64ef0457f26161c467e1167f29d4d9d — feat(ledger): add accounts, transaction register, statement import and export

- **Date:** 2026-12-17 17:28:11 +0530
- **Scope:** 84 files, +11,305 / −97 (reconciled from Git; the paths below match the commit).

- **Changed paths (grouped):**
  - `A` migration: `src-tauri/migrations/0002_import.sql` (import refs, batches with five sources,
    CSV mappings, `(date, id)` register indexes); `M` `src-tauri/src/database/migrations.rs`
  - `A` Rust import and export: `src-tauri/src/import/{mod,text,csv,ofx,qif,camt,mt940,ledger,fixture_tests}.rs`,
    `src-tauri/src/export/{mod,xlsx,tests}.rs`, `src-tauri/src/commands/import.rs`
  - `M` Rust ledger: `src-tauri/src/database/repo/{transactions,payees}.rs` (keyset pages,
    summary, bulk update and delete, reconcile, payee merge and usual category, plan and speed
    tests), `src-tauri/src/models/ledger.rs`, `src-tauri/src/commands/{ledger,backup,mod}.rs`,
    `src-tauri/src/lib.rs`, `src-tauri/src/backup/mod.rs` (golden-v2 fixture and test),
    `src-tauri/build.rs`, `src-tauri/capabilities/default.json`, `src-tauri/Cargo.toml`,
    `src-tauri/Cargo.lock`
  - `A` generated: `src-tauri/permissions/autogenerated/{account_reconcile,import_*,payee_merge,payee_usual_category,transaction_bulk_*,transaction_export,transaction_summary}.toml`
    (11 commands, written by `tauri-build`)
  - `A` fixtures: `src-tauri/tests/fixtures/golden-v2.cunevabak`,
    `src-tauri/tests/fixtures/import/*` (8 statements); `M` `.gitattributes` (keep them byte for
    byte)
  - `A` frontend: `src/stores/ledger.ts`, `src/services/statements.ts`,
    `src/lib/{register,accounts}.ts`, `src/components/ledger/*` (register, editor, amount pad,
    row, bulk edit, category select, account dialog), `src/pages/{transactions,accounts,categories,payees,import}/*`,
    `src/__tests__/{register,import}.test.ts`
  - `M` frontend: `src/services/ledger/{types,tauri,preview}.ts`, `src/router/{pages,routes}.ts`
    (record pages at `/<section>/:id`), `src/components/shared/ConfirmDialog.vue`,
    `src/__tests__/phase6.test.ts`, `scripts/a11y-check.ts` (scans record pages), `package.json`,
    `bun.lock`
  - `M` docs: `DEVELOPMENT_PHASES.md`, `PROJECT_SHEET.md` (D12–D18), `CHANGELOG.md`,
    `doc/{architecture,tech-stack,technical-log}.md`
- **Description:**
  - Accounts with net worth, detail, archive and reconcile; a virtual transaction register with
    views, search, filters, bulk edit and delete, and export of what is shown; quick-add with an
    amount pad and the payee's usual category; transfers and splits; categories, payees (merge)
    and tags.
  - Statement import from CSV, OFX/QFX, QIF, CAMT.053 and MT940 with international number, date,
    encoding and currency handling, a preview where every detected setting can be changed,
    duplicate detection, one SQL transaction per import, and undo by batch.
  - Export to CSV, XLSX (written on `zip`) and JSON, read back in tests.
  - Fixed: the shared confirmation dialog answered "no" to every confirmation (from the starter).
  - Checks: Vitest 12 files / 310 tests, `cargo test` 156 (3 ignored: two fixture generators and
    the timing test). Emulator: 33/35 on the debug APK with 10,000 transactions; the two misses
    are scrolling frame rates on a software-rendered emulator (see DEVELOPMENT_PHASES.md).

## c20515b445ecfc4eb2fb193d5925b00cd5c59f6a — feat(planning): add rules, schedules and local alerts

- **Date:** 2026-12-19 18:41:04 +0530
- **Scope:** 60 files, +6,445 / −102 (reconciled from Git; the paths below match the commit).

- **Changed paths (grouped):**
  - `A` Rust services: `src-tauri/src/services/{mod,dates,recurrence,rules}.rs`;
    `A` shared cases `src-tauri/tests/fixtures/rules-schedules-cases.json`
  - `M` Rust: `src-tauri/src/database/repo/{rules,schedules,transactions,payees}.rs` (rule engine
    on entry, preview and apply; schedule validation, upcoming, post, skip, auto-post),
    `src-tauri/src/import/{ledger,fixture_tests}.rs` (rules on import),
    `src-tauri/src/commands/{ledger,planning}.rs`, `src-tauri/src/models/ledger.rs`
    (amount direction, weekend shift, transfer schedule id), `src-tauri/src/lib.rs`,
    `src-tauri/build.rs`, `src-tauri/capabilities/{default,mobile}.json`
  - `A` generated: `src-tauri/permissions/autogenerated/{rule_preview,rule_apply,schedule_upcoming,schedule_post,schedule_skip,schedule_auto_post}.toml`
    (6 commands, written by `tauri-build`)
  - `A` frontend: `src/lib/{recurrence,rules}.ts`, `src/services/alerts.ts`,
    `src/composables/useScheduleDuties.ts`, `src/components/planning/*`,
    `src/pages/{rules,schedules,dashboard}/*`, `src/pages/settings/NotificationSettings.vue`,
    `src/__tests__/planning.test.ts`
  - `M` frontend: `src/services/ledger/{types,tauri,preview}.ts`, `src/services/statements.ts`,
    `src/pages/import/ImportPage.vue`, `src/pages/settings/SettingsPage.vue`,
    `src/router/pages.ts`, `src/config/settings.ts`, `src/App.vue`, `src/layouts/{Desktop,Mobile}Layout.vue`,
    `src/__tests__/{import,phase4}.test.ts`, `package.json`, `bun.lock`
  - `M` docs: `DEVELOPMENT_PHASES.md`, `PROJECT_SHEET.md` (D19–D21), `CHANGELOG.md`,
    `doc/{architecture,tech-stack,technical-log}.md`
- **Description:**
  - Rules engine in Rust (payee step, then category and tag step; fill-empty by default) run on
    manual entry, import and auto-post; match preview with a hidden-rule warning; apply to past
    transactions after a safety backup.
  - Schedules: date math without drift (month-end clamp, last day, leap years, weekend shift),
    upcoming list, post with a checked sheet, skip, auto-post after unlock with clock checks.
  - Local alerts through the notification plugin: inexact alarms 14 days ahead at 09:00, private
    by default; Settings → Notifications; an overdue banner.
  - The TypeScript copies of the engines and Rust run the same JSON cases.
  - Alerts are scheduled with the plugin's `batch` command (so `cancelAll` removes stale ones);
    allowing notifications sets them at once. After a reboot they return when Cuneva is opened:
    the plugin's own restore (2.8.1) saves nothing usable.
  - Checks: Vitest 13 files / 369 tests, `cargo test` 197 (3 ignored). Emulator: 36/36 on the
    debug APK (see DEVELOPMENT_PHASES.md).

## 2f0f72b15e558a0105f735527bf7a07befe7073e — feat(budget): add envelope budget, reports, dashboard and currencies

- **Date:** 2026-12-20 00:30:44 +0530
- **Scope:** 66 files, +5,670 / −281.

- **Changed paths (grouped):**
  - `A` migration `src-tauri/migrations/0003_fx_transfers.sql` (rebuilt `ledger_violations` view);
    `M` `src-tauri/src/database/migrations.rs`
  - `A` Rust: `src-tauri/src/services/{budget,fx}.rs`, `src-tauri/src/database/repo/reports.rs`,
    `src-tauri/src/import/rates.rs`; `M` `src-tauri/src/money.rs` (rate division),
    `src-tauri/src/database/repo/{budget,currencies,transactions,mod}.rs`,
    `src-tauri/src/models/ledger.rs`, `src-tauri/src/commands/{ledger,planning,import}.rs`,
    `src-tauri/src/{lib,services/mod,import/mod,backup/mod}.rs`, `src-tauri/build.rs`,
    `src-tauri/capabilities/{default,mobile}.json`
  - `A` generated: `src-tauri/permissions/autogenerated/{budget_view,budget_copy_last_month,report_run,rate_in_effect,rate_import_preview,rate_import_commit}.toml`
    (6 commands, written by `tauri-build`)
  - `A` fixtures: `src-tauri/tests/fixtures/budget-cases.json`, `golden-v3.cunevabak` (made in the
    Linux container), `rates/{rates-list,rbi-reference,ecb-eurofxref}.csv` (synthetic values);
    `M` `.gitattributes` (rate fixtures kept byte for byte)
  - `A` frontend: `src/lib/budget.ts`, `src/services/rates.ts`,
    `src/components/ledger/RateImportDialog.vue`, `src/pages/budget/BudgetPage.vue`,
    `src/pages/reports/ReportsPage.vue`, `src/pages/settings/CurrencySettings.vue`,
    `src/__tests__/phase7.test.ts`
  - `M` frontend: `src/lib/money.ts`, `src/stores/ledger.ts`, `src/services/ledger/{types,tauri,preview}.ts`,
    `src/services/alerts.ts`, `src/composables/useScheduleDuties.ts`, `src/config/settings.ts`,
    `src/components/ledger/TransactionEditor.vue`, `src/pages/dashboard/DashboardPage.vue`,
    `src/pages/settings/{SettingsPage,NotificationSettings}.vue`, `src/router/pages.ts`,
    `src/__tests__/{phase4,phase5}.test.ts`
  - `M` CI: `.github/workflows/{ci,release,release-tag}.yml`
  - `M` docs: `DEVELOPMENT_PHASES.md`, `PROJECT_SHEET.md` (D22–D25), `CHANGELOG.md`,
    `doc/{architecture,development,tech-stack,technical-log}.md`
- **Description:**
  - Envelope budget computed in Rust (`services/budget.rs`) from a month view in INR: carried,
    assigned, activity, available, To budget, rollover per category (D22), copy last month.
    The TypeScript copy runs the same hand-computed JSON cases.
  - Exchange rates: rate in effect on a date (saved, inverted or through the base currency), a
    rate book for conversions; amounts with no rate are left out and counted (D23). Rate CSV
    import (list, RBI per-unit, ECB cross) with preview, audit row and currencies switched on.
  - Reports from SQL: income and expense matching the transaction summary, spending by category,
    trends, net worth at each month end, at each date's rate; ECharts views with PNG and CSV export.
  - Transaction editor: amounts in another currency with a prefilled rate and a live INR preview;
    transfers between currencies by rate or amount received. Migration 0003 makes SQLite check
    both sides of such a transfer (D25); schema 3, golden v3 fixture, v1 and v2 still restore.
  - Indian grouping for INR (D24); a real dashboard; Settings › Currency.
  - Budget alerts at 80% and 100% per category and month through the plugin's `notify` command
    (not stored by the plugin, so the schedule alerts' `cancelAll` keeps them); private by default.
  - CI and release trimmed to Android: one Linux Rust job, no desktop compile, no desktop release
    jobs or desktop signing secrets.

## 8a9da879c263d8e0a4e1229062a067a0403bd884 — feat(android): ship Cuneva for Android only and finish it for release

- **Date:** 2026-12-20 10:28:27 +0530
- **Scope:** 109 files, +2,228 / −1,453. Phases 8 and 9 in one commit, described in two parts
  below. The version files moved to the next commit (`a396661`).

### Part 1 — Phase 8: Android only, packaging and device checks

- **Changed paths (grouped):**
  - `D` desktop parts: `src-tauri/src/tray.rs`, `src-tauri/src/commands/system.rs`,
    `src-tauri/capabilities/desktop.json`, `docker/windows-cross.Dockerfile`,
    `scripts/{smoke-native,a11y-check}.ts`, `scripts/lib/tauri-webdriver.ts`, the desktop icons
    (`icon.icns`, `icon.ico`, `Square*Logo.png`, `StoreLogo.png`) and the generated
    `src-tauri/permissions/autogenerated/{tray_available,tray_menu_action}.toml`
  - `A` Rust: `src-tauri/src/commands/alerts.rs`, `src-tauri/src/services/alert_plan.rs`,
    `src-tauri/src/export/report.rs`; `M` `src-tauri/src/{lib,commands/mod,commands/planning,services/mod,export/mod,export/xlsx,export/tests}.rs`,
    `src-tauri/build.rs`, `src-tauri/Cargo.toml` (no `tray-icon`), `src-tauri/tauri.conf.json`
    (Android bundle only), `src-tauri/capabilities/default.json`
  - `A` generated: `src-tauri/permissions/autogenerated/{report_export,alerts_save_plan}.toml`
    (written by `tauri-build`)
  - `A` Android: `app/src/main/java/dev/vanam/cuneva/{BootReceiver,AlertReceiver}.kt`,
    `app/src/main/res/xml/data_extraction_rules.xml`, `app/src/release/AndroidManifest.xml`;
    `M` `app/src/main/AndroidManifest.xml` (under `src-tauri/gen/android/`)
  - `A` scripts: `scripts/build-android.ts`, `scripts/emulator-check.ts`,
    `scripts/lib/{android-devtools,check-routes}.ts`; `M` `scripts/{collect-bundles,release-manifest,docker.ps1}`,
    `scripts/lib/{bundle-names,release-manifest,release-notes,version-sources}.ts`,
    `scripts/a11y-allowlist.json`, `package.json`, `eslint.config.js` (ignores `test-results/`)
  - `M` frontend: `src/services/{alerts,db,statements}.ts`, `src/pages/reports/ReportsPage.vue`,
    `src/pages/settings/AppearanceSettings.vue`, `src/pages/access/SetupPage.vue` (contrast)
  - `A`/`M` tests: `src/__tests__/phase8.test.ts`; `src/__tests__/{access,import,phase3,phase4,phase5,phase6}.test.ts`
  - `M` Docker and CI: `compose.yaml`, `docker/toolchain.Dockerfile`, `.github/workflows/ci.yml`
  - `M` docs: `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `DEVELOPMENT_PHASES.md`,
    `doc/{architecture,development,tech-stack,technical-log}.md`
- **Description:**
  - Android only (D10): the tray, desktop capability, Windows cross-compile image, desktop bundle
    settings and icons, desktop release names and the WebDriver smoke and accessibility harness are
    gone. Release names, the manifest gate and the release notes know only APK and AAB.
  - `bun run build:android` (release arm64 APK + AAB with checksums and manifest) and
    `build:android:debug` (x86_64 emulator APK).
  - Manifest: no Android backup or device transfer of the app's data; release builds drop
    `INTERNET` and `ACCESS_LOCAL_NETWORK`; no Android TV entries.
  - Schedule alerts after a restart: the app saves its alert plan (`alerts_save_plan`,
    `alerts-plan.json` with a generation number); a Kotlin boot receiver sets inexact alarms from
    it, and an alert is shown only while its generation is still the saved one, so nothing is
    shown twice once the app sets its own alarms.
  - Excel export on the Reports page: `report_export` writes the view on screen as a one-sheet
    workbook (amounts as numbers, dates and months as Excel dates); a calamine test reads each
    view back and compares totals.
  - `bun run emulator:check` replaces the desktop harness: setup, IPC smoke, every route at phone
    and tablet size and axe-core in light and dark, in the real Android WebView.

### Part 2 — Phase 9: quality, docs and starter cleanup

- **Changed paths (grouped):**
  - `A` frontend: `src/pages/settings/DataSettings.vue`; `M` `src/pages/settings/SettingsPage.vue`,
    `src/pages/{categories/CategoriesPage,payees/PayeesPage,accounts/AccountDetailPage}.vue`,
    `src/components/ledger/AccountDialog.vue`, `src/stores/access.ts`
  - `M` Android: `src-tauri/gen/android/app/src/main/AndroidManifest.xml` (`configChanges`)
  - `A`/`M` tests: `src/__tests__/phase9.test.ts`; `src/__tests__/access.test.ts`
  - `M` scripts: `scripts/lib/android-devtools.ts` (exception locations)
  - `M` `CHANGELOG.md` (the 1.2.0 notes, under `[Unreleased]`)
  - `D` starter leftovers: `docs/screenshots/*.png` (8), `src/components/forms/{DatePicker,DateRangePicker,FileDropzone,MultiSelect}.vue`,
    `src/composables/useNativeAction.ts`, `src/utils/time.ts`, `src/__tests__/time.test.ts`; `M` `src/__tests__/phase6.test.ts`,
    `package.json` and `bun.lock` (`/vue-table`, `vee-validate`, `-validate/zod`, `zod` removed)
  - `A`/`M` docs: `docs/user-guide.md`; `README.md`, `PROJECT_SHEET.md` (§10 name check),
    `DEVELOPMENT_PHASES.md`, `AGENTS.md`, `CONTRIBUTING.md`, `doc/{architecture,releases,tech-stack,technical-log}.md`
- **Description:**
  - Settings › Data was the last "Coming in Phase N" placeholder; it now says where the data is,
    links to Backup and Import, and explains erasing through Android's Clear storage. A stale
    "(Phase 7)" hint in the account dialog is gone. A test keeps placeholders out of pages.
  - Categories, Payees and the account page showed a spinner forever when the ledger failed to
    load; they now show the load error with Try again.
  - The activity also handles `density` and `fontScale`: recreating it (display or font size
    change) left the old, hidden page running, and its background-lock timer locked the app 30 s
    later while it was in use.
  - The setup restore no longer applies "unlocked" in the page before the reload, so the unlock
    work does not start and its replies no longer land in the reloading page as errors.
  - Starter leftovers removed: its demo screenshots, four unused form widgets, `useNativeAction`,
    `utils/time` (and its test) and four unused packages; README and docs describe only what the app has.
  - A user guide for backups, restore and forgotten passwords, and the name check results.

## a3966610a63503dde5461d3028b7c131850df954 — chore(release): v1.2.0

- **Date:** 2026-12-20 10:28:27 +0530
- **Scope:** 6 files, +6 / −4.
- **Changed paths:** `M CHANGELOG.md`, `M VERSION`, `M package.json`, `M src-tauri/Cargo.lock`,
  `M src-tauri/Cargo.toml`, `M src-tauri/tauri.conf.json`.
- **Description:** Version 1.2.0 (Android versionCode 1000 → 1002000), the first Cuneva release;
  `[Unreleased]` → `[1.2.0] - 2026-12-20`. Not 1.0.0, because the GitHub repository keeps the
  starter's tag `v1.1.0`, which `release:check` counts as a release. Merging it tagged this commit
  `v1.2.0`, and the release run made a draft release with a signed APK and AAB.

## 09f15e79a91231177b348ae6412552a9dee724cc — ci(android): verify the release signer and the AAB signature

- **Date:** 2026-12-20 11:07:22 +0530
- **Scope:** 3 files, +61 / −10.
- **Changed paths:** `M .github/workflows/android-build.yml` (the signature step),
  `M src/__tests__/phase5.test.ts` (the workflow tests for it), `M doc/development.md`.
- **Description:** The release build's signature step also checks the AAB (`jarsigner -verify`,
  which must report "jar verified"), fails a release whose APK or AAB is unsigned or signed with
  an Android debug key, and writes each file's signing certificate SHA-256 to the run summary.

## e1811d6bbf3cbd7c61380c3a378cfd454ea29fb9 — chore(release): v1.2.1

- **Date:** 2026-12-20 11:07:22 +0530
- **Scope:** 9 files, +59 / −21.
- **Changed paths:** `M` version 1.2.1: `VERSION`, `package.json`,
  `src-tauri/{tauri.conf.json,Cargo.toml,Cargo.lock}`, `CHANGELOG.md` (`[1.2.1] - 2026-12-20`);
  `M README.md` (status line); `M doc/{releases,technical-log}.md`.
- **Description:**
  - Version 1.2.1 (Android versionCode 1002000 → 1002001), a deliberate patch release with no app
    changes. Merging it tagged this commit `v1.2.1`, but the release build failed (Maven Central
    returned HTTP 429 to the lint tool download), so 1.2.1 has no release.
  - This log: the planning and budget entries carry their `master` commit IDs (the same trees as
    the earlier local commits), and the Phase 8 and 9 snapshots are reconciled with `8a9da87` and
    `a396661`.

## 586b1ccae8d455b34312ca9409955814cebbbee4 — fix(build): skip the release lint check that downloads at build time

- **Date:** 2026-12-20 11:46:09 +0530
- **Scope:** 3 files, +17 / −1.
- **Changed paths:** `M src-tauri/gen/android/app/build.gradle.kts` (`lint { checkReleaseBuilds
  = false }`), `M src/__tests__/phase5.test.ts`, `M doc/development.md`.
- **Description:** Android's release-only lint check (lintVital) downloaded its lint tool and
  Groovy from Maven Central on every release, because the debug builds that fill the CI Gradle
  cache never need them. A 429 there failed the 1.2.1 release build. Release builds now skip it;
  debug builds never ran it.

## d304c5de1b6f39c2259e4e72ef9f10e7f1bc9dc8 — chore(release): v1.2.2

- **Date:** 2026-12-20 11:46:09 +0530
- **Scope:** 9 files, +60 / −27. Tagged `v1.2.2`.
- **Changed paths:** `M` version 1.2.2: `VERSION`, `package.json`,
  `src-tauri/{tauri.conf.json,Cargo.toml,Cargo.lock}`, `CHANGELOG.md` (`[1.2.2] - 2026-12-20`);
  `M README.md` (status line); `M doc/{releases,technical-log}.md`.
- **Description:** Version 1.2.2 (Android versionCode 1002001 → 1002002), from `bun run
  version:auto` (the `fix` commit above). The first release with the 1.2.1 signing check.

## 435bf2f44bd91e65b3a7a55727cc0f4b15be4191 — feat(android): give Cuneva its own app icon

- **Date:** 2026-12-20 16:52:36 +0530
- **Scope:** 31 files, +82 / −233.
- **Changed paths:** `M src-tauri/app-icon.svg`, `A src-tauri/app-icon-foreground.svg`,
  `A src-tauri/app-icon.json`; `M src-tauri/icons/{32x32,64x64,128x128,128x128@2x,icon}.png`;
  `M src-tauri/gen/android/app/src/main/res/mipmap-{m,h,xh,xxh,xxxh}dpi/ic_launcher{,_round,_foreground}.png`,
  `A src-tauri/gen/android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml`,
  `A src-tauri/gen/android/app/src/main/res/values/ic_launcher_background.xml`,
  `D src-tauri/gen/android/app/src/main/res/drawable/ic_launcher_background.xml`,
  `D src-tauri/gen/android/app/src/main/res/drawable-v24/ic_launcher_foreground.xml`;
  `M public/favicon.svg`, `M src/components/shared/AppLogo.vue`; `M CHANGELOG.md`,
  `M doc/{releases,technical-log}.md`.
- **Description:** The installed app showed Tauri's default launcher icon, and the favicon and
  in-app logo used the starter's grid placeholder. A Cuneva mark (a cream clay tablet with
  terracotta cuneiform wedge rows on a teal tile) replaces all three. `src-tauri/app-icon.json` is
  the `tauri icon` manifest: `app-icon.svg` is the full icon and `app-icon-foreground.svg` (the
  tablet alone, scaled into the adaptive-icon safe zone) is the Android adaptive foreground on
  `#0F766E`. `bun run tauri icon src-tauri/app-icon.json` regenerates the PNGs; the desktop and
  iOS files it also writes are deleted, as Cuneva is Android only. The Android template's unused
  green-grid launcher drawables are removed.

## 262414a5573397de442ada783645bb3762aec3c2 — fix(ui): show the delete confirmation above the transaction editor

- **Changed paths:** `M src/components/ui/alert-dialog/AlertDialogContent.vue`,
  `A src/__tests__/confirm.test.ts`; `M CHANGELOG.md`, `M doc/technical-log.md`.
- **Description:** Deleting from the transaction editor asks for confirmation while the editor
  dialog is open. The shared `ConfirmDialog` (mounted once in `App.vue`) is teleported to
  `<body>` before any page dialog, and both used `z-50`, so the confirmation was drawn under the
  editor's overlay while still trapping focus and taps: the app looked frozen until Back. The
  alert-dialog overlay and content now use `z-[60]`. A Vitest case mounts the confirmation and an
  open dialog in that order and checks the confirmation's layer is above the dialog's.

## d4e94d18c66d6fc228e62a108dbb9087e5d9f1fd — fix(transactions): open the register on the newest rows

- **Changed paths:** `M src/components/ledger/TransactionRegister.vue`,
  `M src/__tests__/register.test.ts`; `M CHANGELOG.md`, `M doc/technical-log.md`.
- **Description:** In the Android app the register opened on its oldest rows. The virtual list
  was hidden with `v-show` until the first page arrived; Vue mounts the new rows and runs their
  measuring ref (`virtualizer.measureElement`, which reads `offsetHeight`) before it removes the
  `display: none`, so every row read 0 px. The virtualizer cached those sizes, slid its window to
  the end of the list, and only the last rows were drawn once the list showed. On the emulator all
  152 row measurements of a 77-transaction register read 0 while the summary already showed. The
  list is now rendered with `v-if`, so rows only mount inside a visible list, and its scroll
  margin is measured again whenever it mounts. A Vitest case mounts the Transactions page with
  preview data and fails if any row is measured while the list is hidden.

## a51cccb702c1aae6036bd72f7469699ecfdc56f9 — docs(readme): add app screenshots

- **Changed paths:** `M README.md` (new "Screenshots" section);
  `A docs/screenshots/{phone-dashboard,phone-budget,phone-reports,tablet-budget-dark}.png`;
  `M doc/technical-log.md`.
- **Description:** The README had no pictures of the app. Four screenshots of 1.2.2 (phone
  dashboard, budget and reports, and the 10-inch tablet budget in dark mode), taken on the
  Android 17 emulator in Docker from a debug build with sample data, are added under
  `docs/screenshots/` and shown in a new README section. Documentation only: no version bump or
  release.

## 79e8e38ffcd19538cb6e225efeb598b3df96068a — feat(import): add a CSV template, category and tag columns, and re-import of exports

- **Date:** 2026-12-20 16:52:53 +0530
- **Scope:** 16 files, +888 / −30.
- **Changed paths:** `M src-tauri/src/import/{mod,csv,ledger,fixture_tests}.rs`,
  `M src-tauri/src/commands/import.rs`, `M src-tauri/src/lib.rs`, `M src-tauri/build.rs`,
  `M src-tauri/capabilities/default.json`,
  `A src-tauri/permissions/autogenerated/import_csv_template.toml` (generated by the build);
  `M src/services/statements.ts`, `M src/pages/import/ImportPage.vue`,
  `M src/__tests__/import.test.ts`; `M CHANGELOG.md`, `M PROJECT_SHEET.md`,
  `M doc/{architecture,technical-log}.md`.
- **Description:**
  - New command `import_csv_template` writes a CSV template (`Date, Payee, Category, Amount,
    Currency, Notes, Tags, Reference`, a UTF-8 BOM and two example rows whose payee marks them as
    examples; such rows are skipped on import) to a location from the save dialog. It reads no
    ledger data, so it works while the app is locked.
  - `CsvMapping` gains `category`, `tags` and `cleared` (shown in the mapping step) and `account`,
    `transfer` and `split`. Category headers are guessed by substring, tags and cleared only by
    the whole header, so "Buchungstag" stays a date. A header exactly like Cuneva's CSV export is
    mapped completely; transfer rows and split parts are skipped with a reason, rows for another
    account are skipped in `ledger::analyze`, and the apostrophe the export puts before `=+-@`
    text is removed.
  - Category names match `Group: Category`, or the category name when one group alone uses it;
    tags match by name; both ignore case. The file's category and tags are passed to the rules
    as the current values, so rules fill only what is empty. Unknown names are listed in the
    preview (`unknownCategories`, `unknownTags`) and left off. A reconciled row imports as
    cleared.
  - Tests: the template round trip, cleared cells and the formula guard, the export layout and
    its skips, bank headers that must not map, category/tag/cleared import into the ledger, and a
    Cuneva export imported into a fresh database once and then recognised as duplicates.

## f016922de1b0863e75e0c6727f692359d5c16d28 — feat(reports): add a Visualizations page and dashboard charts

- **Date:** 2026-12-20 16:53:00 +0530
- **Scope:** 24 files, +2,111 / −14.
- **Changed paths:** `A src-tauri/src/database/repo/insights.rs`,
  `M src-tauri/src/database/repo/{mod,reports}.rs`, `M src-tauri/src/commands/planning.rs`,
  `M src-tauri/src/lib.rs`, `M src-tauri/build.rs`, `M src-tauri/capabilities/default.json`,
  `A src-tauri/permissions/autogenerated/insights_run.toml` (generated by the build);
  `A src/lib/insights.ts`, `A src/pages/visualizations/VisualizationsPage.vue`,
  `A src/components/charts/ChartCard.vue`, `A src/components/dashboard/DashboardCharts.vue`,
  `M src/pages/dashboard/DashboardPage.vue`, `M src/services/ledger/{types,tauri,preview}.ts`,
  `M src/config/navigation.ts`, `M src/router/pages.ts`, `A src/__tests__/visualizations.test.ts`,
  `M src/__tests__/navigation.test.ts`; `M CHANGELOG.md`, `M PROJECT_SHEET.md`,
  `M doc/{architecture,technical-log}.md`.
- **Description:**
  - New read-only command `insights_run` (gated like `report_run`): for a period and an optional
    list of accounts, income and spending by day, spending by category, payee and tag, income by
    category, and each account's balance at every month end, in the base currency at each date's
    rate, with missing rates counted. It follows the report's rules, and the report's month
    helpers are now shared with it. The preview ledger computes the same figures.
  - New Visualizations page after Reports (under More on a phone): a Sankey of income flowing to
    spending groups or categories with "Left over" or "Overspent", month-to-date against last
    month and the 3-month average, a group treemap, a daily calendar, top payees, tags, weekday
    averages, income sources and stacked account balances. Period and account filters and a
    compare-with-the-period-before switch; each chart exports PNG and CSV and has an empty state
    and a spoken summary. Charts draw once scrolled into view; the Sankey module is registered
    only in this page's chunk.
  - The dashboard adds a month-to-date line and this month's spending by category, loaded as an
    async component after the first screen.
  - Tests: Rust insights against the report and balance totals, the account filter and input
    checks; Vitest for the chart-data helpers (Sankey sides add up, overspending, folding),
    the preview ledger against its report, and the page's charts and empty states.

## 0b3feaaf126ff9c23e1e82cb8d9123e7a4dcaba7 — docs: reconcile the technical and release logs with merged commits

- **Changed paths:** `M doc/releases.md`, `M doc/technical-log.md`.
- **Description:** The entries for `262414a` and `d4e94d1` get their commit IDs instead of
  "Uncommitted", and the release log is checked against the tags on origin.

## 45e04d296add411549f2f3f2a3bafea9fccd39a2 — test: give the .vue file scan more time on a mounted drive

- **Changed paths:** `M src/__tests__/phase9.test.ts`.
- **Description:** The test that scans every `.vue` file for placeholder text gets a 30 s limit.
  Reading the files from `D:` through WSL's 9P mount took about 4 s, close to Vitest's 5 s default.

## 97e0c156cc04cf7d78a30c957d5bfdd592088ae1 — docs: list visualizations and the CSV template in the README

- **Changed paths:** `M README.md`.
- **Description:** The feature list names the Visualizations page and the CSV import template.

## c35a8c7149e1a2ae0f82eec4654aa0e197926714 — chore(release): v1.3.0

- **Changed paths:** `M CHANGELOG.md`, `M README.md`, `M VERSION`, `M package.json`,
  `M src-tauri/{Cargo.toml,Cargo.lock,tauri.conf.json}`.
- **Description:** `bun run version:auto` bumps 1.2.2 → 1.3.0 (three `feat` commits) and Android
  versionCode 1002002 → 1003000, and rolls the changelog. Merged as PR #8 (`d99c96a`), which
  tagged `v1.3.0`.

## 37532cd7d715cd04d8df6f88856c3946e5e92b79 — feat(access): make the admin password optional

- **Date:** 2026-12-20 19:36:08 +0530
- **Scope:** 22 files, +713 / −107.
- **Changed paths:** `M src-tauri/src/access/{mod,store}.rs`, `M src-tauri/src/commands/{access,backup}.rs`,
  `M src-tauri/src/backup/mod.rs`, `M src-tauri/src/lib.rs`, `M src-tauri/build.rs`,
  `M src-tauri/capabilities/default.json`,
  `A src-tauri/permissions/autogenerated/access_remove_password.toml` (generated by the build);
  `M src/services/{access,backup}.ts`, `M src/stores/access.ts`,
  `M src/pages/access/SetupPage.vue`, `M src/pages/settings/SecuritySettings.vue`,
  `M src/pages/backup/BackupPage.vue`, `M src/__tests__/{access,backup}.test.ts`;
  `M CHANGELOG.md`, `M PROJECT_SHEET.md`, `M README.md`, `M doc/{architecture,technical-log}.md`.
- **Description:**
  - `access.json` may hold `"verifier": null` (PROJECT_SHEET D26). Such a device counts as
    unlocked: Lock, the idle lock and the background lock do nothing, and the restore
    confirmation needs no password. The status gains `hasPassword`.
  - Setup (fresh or restore) takes an optional password; the setup page has "Skip for now",
    which warns first. Settings → Security then shows a reminder and "Set an admin password"
    (no current password), which turns the lock on.
  - New command `access_remove_password` clears the password after the current one is checked;
    a wrong one counts toward the retry wait. The auto-lock settings are kept for a later
    password. Audit rows: `admin_password_skipped`, `admin_password_removed`.
  - Tests: Rust for setup without a password, setting one later, removing one, an old file
    without the field, and a fresh-install restore without a password; Vitest for the skip
    warning, a restore without a password, and setting and removing the password in Security.

## cb9470f7d288b5d1445adb97c21da135b79ef621 — feat(budget): add an optional monthly budget and stop flagging unbudgeted categories

- **Date:** 2026-12-20 19:49:37 +0530
- **Scope:** 31 files, +1,169 / −106.
- **Changed paths:** `A src-tauri/migrations/0004_monthly_budget.sql`,
  `M src-tauri/src/database/migrations.rs`, `M src-tauri/src/services/budget.rs`,
  `M src-tauri/src/database/repo/budget.rs`, `M src-tauri/src/commands/planning.rs`,
  `M src-tauri/src/lib.rs`, `M src-tauri/build.rs`, `M src-tauri/capabilities/default.json`,
  `A src-tauri/permissions/autogenerated/budget_monthly_{set,history}.toml` (generated by the
  build), `M src-tauri/tests/fixtures/budget-cases.json`,
  `A src-tauri/tests/fixtures/monthly-budget-cases.json`; `M src/lib/{budget,insights}.ts`,
  `M src/services/ledger/{types,tauri,preview}.ts`, `A src/components/budget/MonthlyBudgetCard.vue`,
  `M src/pages/budget/BudgetPage.vue`, `M src/pages/dashboard/DashboardPage.vue`,
  `M src/components/dashboard/DashboardCharts.vue`,
  `M src/pages/visualizations/VisualizationsPage.vue`,
  `M src/__tests__/{phase7,visualizations}.test.ts`; `M CHANGELOG.md`, `M PROJECT_SHEET.md`,
  `M README.md`, `M docs/user-guide.md`, `M doc/{architecture,releases,technical-log}.md`.
- **Description:**
  - Schema 4 adds `monthly_budget` (`from_month`, `amount ≥ 0`): an optional overall monthly
    budget that applies from a month until changed; 0 turns it off (D27). Older backups restore
    and migrate forward.
  - `services::budget::monthly` (pure, mirrored in `src/lib/budget.ts`): each month on gets its
    amount plus what was left the month before; an overspend is not carried. Spent is the
    expense-category activity of budget accounts. `budget_view` returns the month's figures as
    `monthly`; new commands `budget_monthly_set` and `budget_monthly_history` (1–120 months).
  - Envelope maths: a category with nothing assigned and nothing carried in is unbudgeted
    (`BudgetLine.budgeted`). It is never counted as overspent, and its spending is given back to
    next month's To budget whatever its rollover setting. The dashboard watch list and the
    Budget page badges follow it; alerts already skipped categories with no money.
  - UI: a Monthly budget card on the Budget page (set, change from a month, turn off); the
    dashboard's budget card shows it; both "This month so far" charts draw it as a dashed line
    (Visualizations only with all accounts); a new 12-month Monthly budget chart on Visualizations
    with PNG and CSV export.
  - Tests: shared JSON cases in Rust and Vitest for both rules (new budget and monthly cases,
    `unbudgeted` lists), the repository month view and history, the preview ledger, the chart
    series helper and the Visualizations page.

## 8eb6461c4b5a1623c9cc848892aba73e4de36f38 — chore(release): v1.4.0

- **Date:** 2026-12-20 19:57:45 +0530
- **Scope:** 9 files, +27 / −14.
- **Changed paths:** `M` version 1.4.0: `VERSION`, `package.json`,
  `src-tauri/{tauri.conf.json,Cargo.toml,Cargo.lock}`, `CHANGELOG.md` (`[1.4.0] - 2026-12-20`);
  `M README.md` (status line); `M doc/{releases,technical-log}.md`.
- **Description:** `bun run version:auto` bumps 1.3.0 → 1.4.0 (two `feat` commits: the optional
  admin password and the monthly budget) and Android versionCode 1003000 → 1004000, and rolls the
  changelog; `bun run release:check` passes. The tag `v1.4.0` is created when the release PR
  merges. Merged as pull request #10, which tagged `v1.4.0` (published 2026-12-20).

## 7fe44d56157abcf098d895fd93723ac4b0652f13 — feat(ui): open payee suggestions and drop-downs as in-app scrollable lists

- **Date:** 2026-12-21 19:13:13 +0530 (merged as pull request #11)
- **Scope:** 14 files, +589 / −55.
- **Changed paths:** `A src/components/ledger/PayeeInput.vue`,
  `M src/components/ledger/TransactionEditor.vue`,
  `M src/components/ui/native-select/{NativeSelect,NativeSelectOption,NativeSelectOptGroup}.vue`,
  `A src/components/ui/native-select/context.ts`, `M src/components/ui/calendar/Calendar.vue`;
  `A src/__tests__/{select.test,selectHelpers}.ts`, `M src/__tests__/{access,import,register}.test.ts`;
  `M CHANGELOG.md`, `M doc/technical-log.md`.
- **Description:**
  - On Android the payee `<datalist>` and every native `<select>` opened a system popup that
    covered the field while typing. The payee field is now `PayeeInput`: a combobox whose
    list sits under the field, is at most about five rows tall and scrolls on its own; matches
    that start with the typed text come first, up to 50; arrows, Enter and Escape work, and a
    tap picks without closing the dialog.
  - On the Android 17 emulator the page keeps its height when the keyboard opens and only the
    visual viewport shrinks, so the dialog runs on behind the keyboard and `scrollIntoView`
    does nothing. `PayeeInput` measures against `visualViewport`, scrolls the dialog up as far
    as it can, then opens the list above the field when there is more room there, shortened
    to the room it has (at least 112px).
  - `NativeSelect` keeps its API (`v-model`, `disabled`, `@change`, `id` / `aria-*` / `class`)
    but now draws reka-ui's Select in popper mode, so all 49 drop-downs on 16 screens switch
    without call-site changes. reka-ui reserves `''` for "nothing chosen", so an option value
    `''` ("All accounts", "No category") is swapped for a private marker inside the list and
    back on the way out. `NativeSelectOptGroup` takes `label` as a prop and draws a group label.
    The list is capped at 20rem or the space left on screen, whichever is smaller, and keeps
    clear of the status and gesture bars (`--safe-top` / `--safe-bottom`).
  - `Calendar` (unused shadcn component) reads the chosen month and year from the new
    `@change` value instead of a DOM event.
  - Tests: Vitest for the select (shown value, groups, `''` round trip, `@change`) and for
    `PayeeInput` (ordering, tap, keyboard, new names, shortening and opening above the field
    for the on-screen keyboard); the setup, security and quick-add tests
    pick options through the list instead of setting a `<select>`, and so do the two CSV column-mapping
    tests in the import page.
  - Checked on the Android 17 emulator (x86_64 debug APK, real taps and keyboard through adb):
    19/19 checks for the payee list with the keyboard open, the category list (fits clear of
    the gesture bar, scrolls, picks), Back closing a list before the dialog, saving, and the
    rule and schedule editors.

## 4d8ca66161075ae1d3961bc9a373d27d934c1549 — chore(release): v1.5.0

- **Date:** 2026-12-21 19:15:55 +0530 (merged as pull request #12, tagged `v1.5.0`)
- **Scope:** 9 files, +28 / −14.
- **Changed paths:** `M` version 1.5.0: `VERSION`, `package.json`,
  `src-tauri/{tauri.conf.json,Cargo.toml,Cargo.lock}`, `CHANGELOG.md` (`[1.5.0] - 2026-12-21`);
  `M README.md` (status line); `M doc/{releases,technical-log}.md`.
- **Description:** `bun run version:auto` bumps 1.4.0 → 1.5.0 (one `feat` commit: the in-app
  lists) and Android versionCode 1004000 → 1005000, and rolls the changelog.

## Uncommitted — docs, then chore(release): v1.6.0

Working-tree snapshot on branch `feat/custom-dashboards`; the commits follow the one below.
Reconcile this entry from Git on the next refresh.

- **Changed paths:** `A PRIVACY.md`, `M README.md`, `M {CODE_OF_CONDUCT,CONTRIBUTING,SECURITY,SUPPORT}.md`,
  `M .github/ISSUE_TEMPLATE/{bug_report,feature_request}.yml`, `M docs/user-guide.md`;
  `M docs/screenshots/phone-{dashboard,budget}.png`, `M docs/screenshots/tablet-budget-dark.png`,
  `A docs/screenshots/{phone-dashboard-edit,phone-transactions,phone-visualizations,tablet-visualizations}.png`,
  `D docs/screenshots/phone-reports.png`; then the version files, `CHANGELOG.md` and `doc/releases.md`.
- **Description:** The README is written for people who use the app first, with new screenshots
  from the Android emulator (made-up data). A privacy page is new. Text left over from the starter
  template is gone from the community files, and the user guide treats the admin password as
  optional, as it has been since 1.4.0. Version 1.5.0 → 1.6.0.

## Uncommitted — feat(dashboard): custom dashboards, full-width charts and a menu swipe

Working-tree snapshot on branch `feat/custom-dashboards`; its commit ID is assigned when it is
committed. Reconcile this entry from Git on the next refresh.

- **Changed paths:** `A src/config/charts.ts`, `A src/components/charts/{chartViews.ts,CatalogueChart.vue}`,
  `M src/components/charts/ChartCard.vue`;
  `A src/lib/{dashboards,period}.ts`, `A src/stores/dashboards.ts`,
  `A src/composables/{useChartContext,useDashboardData,useSeen,useSwipe}.ts`;
  `A src/components/dashboard/{AddItemSheet,AddToDashboard,DashboardBoard,DashboardChart,ItemDialog,MissingRates,PanelCard}.vue`,
  `A src/components/dashboard/panels/{Budget,Figures,Recent,Upcoming}Panel.vue`,
  `D src/components/dashboard/DashboardCharts.vue`;
  `M src/pages/{dashboard/DashboardPage,reports/ReportsPage,visualizations/VisualizationsPage}.vue`;
  `M src/layouts/MobileLayout.vue`, `M src/components/layout/MobileDrawer.vue`;
  `A src/__tests__/{chart-exports,dashboards,swipe}.test.ts` and a snapshot,
  `M src/__tests__/visualizations.test.ts`;
  `M CHANGELOG.md`, `M README.md`, `M PROJECT_SHEET.md` (D28), `M docs/user-guide.md`,
  `M doc/{architecture,releases,tech-stack,technical-log}.md`.
- **Description:**
  - The 15 charts of Visualizations and Reports move into one catalogue. A snapshot of every
    option and CSV was recorded from the 1.5.0 code first and matched after the move. Two options
    then changed on purpose: the group treemap starts at the left edge (it was cut off on the
    right), and the month-to-date chart leaves room for a second legend row.
  - Dashboards: create, rename, duplicate, reorder, reset, delete; add, move, configure and remove
    items. Saved in the `settings` table; no schema or Rust change.
  - Charts fill the width on a phone and sit in two columns from 768 px.
  - A quick swipe right opens the menu, a swipe left closes it.
  - Checked: 485 frontend and 237 Rust tests, lint, types, clippy, build. On the Android 17
    emulator (x86_64 debug APK): 18/18 checks for the swipe with real touches, saved dashboards and
    the phone and tablet widths, and `emulator:check` 51/51 with no accessibility findings.
