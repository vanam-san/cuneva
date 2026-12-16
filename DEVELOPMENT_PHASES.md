# Development phases — Cuneva

Status: **approved 2026-12-15; Phases 0–1 accepted, Phase 2 complete (2026-12-16), awaiting owner review.** Use with
[PROJECT_SHEET.md](PROJECT_SHEET.md) and `AGENTS.md`. Each phase ends at a gate with a completion
report: what changed, the commands run and their real results, what is untested, and the risks.
Work stops at every gate for the owner's go-ahead. Every phase refreshes `doc/` when it changes
architecture, dependencies or history.

**Toolchain rule: Docker only. Nothing is installed on the host.** Checks run at every gate,
through `scripts/docker.ps1`:
`bun run lint`, `bun run typecheck`, `bun run test`, `bun run build`, `cargo fmt --check`,
`cargo clippy --all-targets -D warnings`, `cargo test`.

## Phase 0 — Bootstrap and feasibility spikes
**Work:** Copy the starter into the project folder without its `.git` history. Run `git init`.
Rename the product to Cuneva: identifier, crate and lib, Docker image names, and the release name prefix
(`Cuneva_`). Set `VERSION` to 0.1.0. Rewrite the README for Cuneva, including the "About the name" section (PROJECT_SHEET §11). Build the dev and Android Docker images, then run the
baseline checks on the unmodified copy.
**Spikes (throwaway branch):**
- (a) Tauri dialog and fs plugins **read and write a `content://` file on Android** (SAF open and save).
- (b) `VACUUM INTO` a snapshot while WAL is on.
- (c) `argon2` crate timing on the Android emulator.
- (d) a release APK without the `INTERNET` permission still loads the webview.
- (e) `allowBackup=false`.
- (f) **Windows cross-compile in Docker:** add the `windows-cross` service (nsis, lld, llvm,
  clang, cargo-xwin, MSVC target). Build the unmodified starter as an NSIS `setup.exe`. With your
  OK, install it per-user on this PC or in Windows Sandbox to confirm it launches. Fall back to
  MinGW if needed.

No host installs in any phase; every command runs through `scripts/docker.ps1`.
**Gate:** The baseline checks pass, or existing failures are recorded. Each spike has evidence.
The owner confirms decisions D1–D7.

### Phase 0 result (2026-12-16)

| Item | Result | Evidence |
|---|---|---|
| Baseline (unmodified starter v1.1.0) | Pass | All 8 checks in Docker: lint, typecheck, Vitest 8 files, build, fmt, clippy `-D warnings`, `cargo test` 16 tests |
| Rename to Cuneva, version 0.1.0 | Done | All 8 checks pass after the rename (Vitest 8 files / 233 tests, `cargo test` 16). One test case adapted (raw name with a space). |
| (a) Android SAF read and write | **Pass** | Save as… wrote `note.txt` through the system picker to `content://com.android.providers.downloads.documents/document/14` (19 bytes, exact). Open… read a Windows-made file from `content://…/document/msf%3A21` with ₹, é, 漢 intact and `stat` working. |
| (b) `VACUUM INTO` snapshot under WAL | **Pass** (Linux and Android) | 20 MB un-checkpointed WAL plus an open reader: snapshot is one rollback-journal file, 5,000 rows, `integrity_check` ok, Unicode intact. **The Android and Linux snapshots are byte-identical** (SHA-256 `5777ef20…`, 143,360 bytes). Bundled SQLite 3.55.0 on both. |
| (c) Argon2id timing | Pass (x86_64) | Container: 79 / 119 / 341 ms; Android x86_64 emulator: 52 / 79 / 192 ms for m=19 MiB t=2, m=46 MiB t=1, m=64 MiB t=3. **Real ARM phone not measured**; pick final parameters in Phase 3. |
| (d) No `INTERNET` permission | **Pass, one finding** | `tools:node="remove"` strips `INTERNET`; the app loads fully offline (dashboard, charts, SQLite migration). A library adds `ACCESS_LOCAL_NETWORK` (Android 17), to be removed in Phase 8. |
| (e) `allowBackup=false` | **Pass** | Merged manifest has `allowBackup=false`, `fullBackupContent=false`, `dataExtractionRules`; `dumpsys` flags lack `ALLOW_BACKUP`. |
| (f) Windows cross-compile in Docker | **Builds**; not yet run on Windows | `windows-cross` image (NSIS 3.11, clang/lld 19.1.7, cargo-xwin 0.19.2) built the starter installer, 5,134,156 bytes, SHA-256 `2779de23…`, Rust compile 3 m 12 s. Installing it on this PC or in Windows Sandbox needs the owner's OK. |

Spike edits (Android manifest, data extraction rules) were made in a scratch copy only; they land in the repo in Phase 8.

## Phase 1 — Strip the showcase, build the app shell
**Work:**
- Remove the showcase pages and their dependencies: FullCalendar, Leaflet, Tiptap, CodeMirror,
  world-atlas, the chat, kanban and media data, the demo auth, and the native playground.
- Update the navigation for desktop sidebar and mobile bottom nav: Dashboard, Transactions,
  Accounts, Budget, Reports, plus More (Schedules, Rules, Categories, Payees, Import, Backup,
  Settings).
- Add the routes for setup and unlock, with a route guard.
- Tighten CSP and capabilities to local-only.
- Update tests and the a11y allowlist.

**Gate:** All checks pass. Every route renders with labelled "coming in Phase N" empty states.
There are no horizontal-scroll problems on mobile, the axe scan is clean, and the browser preview
works.

### Phase 1 result (2026-12-16)

| Item | Result | Evidence |
|---|---|---|
| Showcase removed | Done | 14 page folders, demo data, demo auth, notifications demo and the native playground deleted; 34 npm packages removed; `Cargo.lock` 505 → 453 packages; clipboard-manager and global-shortcut plugins removed |
| Navigation | Done | Main: Dashboard, Transactions, Accounts, Budget, Reports. More: Schedules, Rules, Categories, Payees, Import, Backup, Settings. The Android bottom bar shows the five Main sections plus More (drawer). |
| Setup and unlock routes, guard | Done | `/setup` and `/unlock` render full-screen. `accessRedirect` is tested for all four states and wired into the router. The status stays `inactive` until Phase 3. |
| CSP and capabilities | Local-only | No remote origin in the CSP (test). No shell, HTTP, clipboard, notification, global-shortcut, window-control or directory-listing permission, and no fs scope (tests). |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 7 files / 233 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 9 tests |
| Every route renders | Pass | 21 routes (12 sections, 7 settings pages, setup, unlock, not-found) in the browser preview (`vite preview` of the build) |
| axe scan, WCAG 2.1 A/AA | **Clean** | axe-core 4.14.1 run in the browser preview on 21 routes × light/dark at 1024, 1440 and 375 px: 0 violations. One contrast hit appeared only while the sidebar was still animating in; it does not reproduce on a settled page. |
| Mobile overflow | None | 375 px: no horizontal overflow on any route; no bottom-bar label is truncated |

**Not run in Phase 1:**
- `bun run a11y:check` and `bun run smoke:native` against a Linux debug build. Both need a full
  Tauri debug build, which was skipped to keep the load on this PC light. The smoke test was
  updated for the new command set, but it has not been run.
- No Android or Windows build was made in this phase.

## Phase 2 — Data core (Rust)
**Work:**
- Migration 0001 (see sheet §3).
- A `Money` type in minor units with checked arithmetic. Currency-aware decimal places
  (INR 2, JPY 0, KWD 3). Exchange rates stored as exact decimal strings, with conversion rounded
  half-even to the target currency.
- Currencies seeded from ISO 4217, with INR as the base and enabled at first run.
- UUIDv7 IDs.
- Repositories and typed commands for accounts, categories, payees, tags, transactions (transfers
  and splits), budgets, rules, schedules, exchange rates and settings.
- Balance queries.
- Seed default categories at first run.
- A TS service layer with a localStorage fallback for the browser preview.

**Gate:** CRUD, constraint, transfer and split integrity, balance and migration tests pass in
`cargo test`. Data survives a reopen.

### Phase 2 result (2026-12-16)

| Item | Result | Evidence |
|---|---|---|
| Migration 0001 | Rewritten | The sheet §3 tables, plus `ledger_edits`, the `ledger_violations` view and 7 triggers. 155 ISO 4217 currencies, INR as the enabled base. Starter tables removed. Tests: tables, view, trigger count, `integrity_check`, `foreign_key_check`, idempotent re-run, newer schema refused. |
| Money and rates | Done | `Money` is i64 minor units capped at ±(2^53−1), with checked arithmetic. `Rate` is exact decimal text. Conversion is half-even across 0, 2 and 3 decimal places. Tests: $50 × 83.20 = ₹4,160.00; ¥ and KD cases; ties; overflow. Mirrored in `src/lib/money.ts` with BigInt (Vitest). |
| IDs | UUIDv7 | `uuid` crate (feature `v7`), already in the lock, so no new package; time-ordered (test). |
| Repositories and commands | 48 commands | Accounts, categories, payees, tags, transactions (with transfers and splits), budgets, rules, schedules, exchange rates, currencies, `meta`, balances. Each is declared in `build.rs` and granted once (existing capability test). No command accepts SQL. |
| Ledger integrity | **Enforced by SQLite** | Raw SQL is refused for an unopened group, an unbalanced split, a one-sided or uneven transfer, a categorized transfer between on-budget accounts, and edits to a closed group (test `database_itself_refuses_unbalanced_ledgers`). The repository rejects the same cases first with readable messages. |
| Balances | Match fixture | Hand-computed fixture: per-account balance, cleared balance, as-of date, splits counted once, per-currency assets, liabilities and net, and both sides of a transfer between currencies. |
| First run | Seeded once | `meta` (`db_id`, platform) and 11 groups of default categories; a second open does not reseed. A Phase 1 development file is moved aside as `cuneva.db.phase1-<time>` with its data intact (test). |
| Reopen | Pass | Settings, an account, a transaction and `db_id` survive closing and reopening a file on disk (test `data_survives_reopen`). |
| TS service layer | Done | `LedgerBackend` interface; `tauriLedger` (IPC) and `previewLedger` (localStorage, labelled preview data). A test checks every wrapper names a registered command. |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 8 files / 243 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 48 tests (0.37 s) |

**Not run in Phase 2:**
- `bun run smoke:native` (now covers a ledger round trip and restart) and `bun run a11y:check`.
  Both need a full Tauri debug build, which was skipped to keep the load on this PC light.
- No Android or Windows build was made. The data layer is plain Rust and bundled SQLite, so it
  has no platform-specific code, but it has not run on those targets yet.
- No UI uses the ledger yet (Phase 5 onward); the browser preview looks the same as after Phase 1.

## Phase 3 — Admin access and first-run setup
**Work:**
- An `access` module: Argon2id verifier in `access.json`, a lock state held in Rust, a `Locked`
  error on gated commands, and slower retries after failures.
- Commands for setup, unlock, lock, and change password.
- A setup wizard: Create new or Restore (restore is enabled in Phase 4), currency, and admin
  password with confirmation.
- An unlock screen, auto-lock on idle, and lock on Android pause (optional).

**Gate:**
- Wrong passwords are rejected and gated commands refuse while the app is locked.
- An interrupted password change cannot leave the app unusable (write a temporary file, then rename).
- Tests cover all of the above.

## Phase 4 — Portable backup and restore (the cross-platform core)
**Work:**
- `.cunevabak` export: `VACUUM INTO`, integrity check, SHA-256, manifest, ZIP.
- Restore pipeline: stage → validate → safety backup → atomic swap → migrate → roll back on failure.
- Desktop: native dialogs. Android: SAF `content://` open and save.
- Automatic rotating backups on desktop (daily, keep 30, plus safety backups).
- **Fresh-install restore** forces a new admin password. Restore on an existing install requires
  the current password.
- Backup history UI. A warning that backups are not encrypted.

**Gate:**
- Rust tests: the round trip is lossless; the app rejects a corrupt ZIP, a bad checksum, a foreign
  SQLite file, a newer schema, and a truncated file.
- A restore that fails partway leaves the original data intact.
- Fresh-install restore sets the new password and rejects the old one.
- **Golden fixture:** a `.cunevabak` made in the Linux container is committed and restored in tests.
- Manual: export on the Android emulator → restore in the Linux build, and the reverse, with
  matching counts and balances.

## Phase 5 — Accounts, transactions, categories, import
**Work:**
- Accounts: list, detail, archive, net worth.
- Transaction register: virtualized table on desktop and a card list on mobile; transfers;
  splits; cleared and reconciled; search and filters; bulk edit.
- Day, week and month views.
- Desktop: keyboard-first inline entry and command-palette actions.
- Android: quick-add button with an amount pad. Choosing a payee fills in its usual category.
- Ledger-integrity triggers: split sums, transfer pairs.
- Category, payee and tag management, including payee merge.
- Import: CSV (mapping saved per account), OFX/QFX and QIF. Date and number formats, preview,
  duplicate detection, undo by batch.
- Export: CSV, XLSX and JSON.

**Gate:**
- Component and Rust tests pass.
- 10,000 transactions stay responsive (measured).
- Import fixtures for CSV, OFX and QIF give exact counts and amounts.
- The triggers reject bad splits and bad transfers.
- Exported XLSX and JSON files read back correctly.

## Phase 6 — Rules and schedules
**Work:**
- Rules engine (ordered conditions and actions) applied on create and import, with a match
  preview and retroactive apply.
- Schedules: recurring templates, upcoming list, post or skip, auto-post on open, dashboard widget.
- Local alerts through the notification plugin, each switchable: a bill due in N days, an
  overdue scheduled item. Budget-threshold alerts at 80% and 100% are wired in Phase 7.

**Gate:** Rule matching and schedule date math are unit-tested, including month-end, leap year
and timezone edge cases.

## Phase 7 — Budget, reports, dashboard, multi-currency
**Work:**
- Envelope budget month view: assigned, activity, available, "To budget", rollover, copy last month.
- Currencies: enable more in Settings and keep a manual exchange-rate history by date.
- Foreign-currency transactions: pick a currency, enter the amount and rate (prefilled from the
  latest saved rate), and see a live INR preview; both amounts are saved.
- Accounts in a foreign currency, and transfers between currencies.
- Reports and net worth convert to INR with the rate in effect on each date.
- Indian number formatting (₹1,23,456.78).
- Import exchange rates from a CSV file (for example an RBI or ECB reference-rate download, loaded by hand).
- Budget-threshold notifications at 80% and 100% per category.
- Reports (ECharts): spending by category, income vs. expense, cash flow, net worth, trends.
  PNG and CSV export.
- Real dashboard.

**Gate:** Budget math matches hand-computed fixtures. Reports match SQL totals. Charts render on
mobile. Currency tests cover the cases below.
- Rounding: $50 × 83.20 = ₹4,160.00; ¥ with 0 decimals; KWD with 3.
- A rate change affects only later dates.
- A transfer between currencies balances on both sides.

## Phase 8 — Packaging and cross-device verification (all in Docker)
**Work:**
- Bundle config for Windows (NSIS, cross-compiled in the `windows-cross` service), Linux
  (AppImage, deb, rpm) and Android (APK and AAB). Drop the macOS targets.
- A `scripts/docker.ps1 -Windows` switch, plus a `bun run build:all` helper that builds all three
  in Docker.
- Android manifest edits: `allowBackup=false`; no `INTERNET` permission in release if spike (d)
  passed.
- Signing: Android keystore from a git-ignored file or environment variables. Windows code signing
  is optional; unsigned builds are named `_unsigned`.
- The starter's GitHub Actions workflows stay in the repo, trimmed to Linux, Android and Windows,
  but are not run until you create a repo and approve a push.

**Gate:**
- Linux, Android and Windows builds come out of Docker with correct names and checksums.
- Linux: tests run in the container.
- Android: the emulator runs in the `android-emulator` container.
- Windows: the `setup.exe` is installed on this PC or in Windows Sandbox, with your OK.
- The cross-device restore matrix (Windows ↔ Linux ↔ Android) is recorded with evidence.
- Anything not verified is listed.

## Phase 9 — Quality, docs and release 1.0.0
**Work:** Accessibility pass, error and empty states, a performance check, a no-network check,
README and user guide (backup, restore, password reset), CHANGELOG, `doc/` refresh, and the
release PR `chore(release): v1.0.0`. **Name clearance (D1):** search the IP India and USPTO registers, Google Play and the domain for "Cuneva"
before tagging the release (see PROJECT_SHEET §10).
**Gate:** The definition of done in PROJECT_SHEET §8 is met with evidence. The release PR is ready
for `APPROVE PR`.

## Milestones

| Milestone | After phase | Outcome |
|---|---|---|
| M1 Foundation | 2 | App shell and data layer |
| M2 Portable and secure | 4 | Lock, setup, cross-platform backup and restore working |
| M3 Usable tracker | 6 | Day-to-day expense tracking with import, rules and schedules |
| M4 Budgeting | 7 | Budgets and reports |
| M5 Release | 9 | Signed builds for Windows, Linux and Android |

## Risks

| Risk | Mitigation |
|---|---|
| Android `content://` read and write through the Tauri plugins behaves differently from desktop paths | Spike (a) in Phase 0. Fallback: a small Rust command using the plugin's file handle. |
| Windows cross-compile from Linux is less proven than a native build, and has no MSI | Spike (f) in Phase 0; MinGW fallback; NSIS only. The app is tested by installing the produced setup.exe on Windows. |
| `cargo-xwin` downloads the Microsoft SDK under Microsoft's license | Stated in D6; you accept it by approving. MinGW avoids it. |
| The Android emulator in Docker needs `/dev/kvm` (WSL 2) | Checked in Phase 0. If it is missing, test on a phone over USB is not possible from Docker; sideload the APK by hand instead. |
| The app lock is not encryption | Documented in the UI and README. Optional encrypted backups after v1.0 (D5). |
| A backup with a newer schema restored into an older app | Refused with a clear message. Migrations only move forward. |
| Users think restore merges two devices | The UI says restore **replaces** the data. Merge is out of scope. |
| Large Docker images (about 5 GB for Android) | Built once and cached in Docker volumes. |
