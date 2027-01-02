# Development phases — Cuneva

Status: **approved 2026-12-15; Phases 0–1 accepted, Phase 2 complete (2026-12-16); Phase 3 accepted
(2026-12-16); Phase 4 accepted (2026-12-17); Phase 5 complete (2026-12-17), awaiting acceptance; Phase 6 complete (2026-12-19), awaiting acceptance; Phase 7 complete (2026-12-20); Phase 8 complete (2026-12-20); Phase 9 complete (2026-12-20), awaiting acceptance.** Use with
[PROJECT_SHEET.md](PROJECT_SHEET.md) and `AGENTS.md`. Each phase ends at a gate with a completion
report: what changed, the commands run and their real results, what is untested, and the risks.
Work stops at every gate for the owner's go-ahead. Every phase refreshes `docs/` when it changes
architecture, dependencies or history.

> **Scope change (2026-12-16): Cuneva is Android only** (PROJECT_SHEET D10). Phases 3–9 below are
> written for Android. The Phase 0–2 records are kept as history; their Windows and Linux items
> (spike (f), the `windows-cross` service, desktop smoke tests) no longer count toward any gate.
> The desktop code and build setup inherited from the starter were removed in Phase 8.
> **Superseded on 2027-01-02 (D31):** Windows and Linux apps were added after the phases ended.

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
- An `access` module: Argon2id verifier (64 MiB, t=3, p=1) in `access.json`, a lock state held in
  Rust, and slower retries after failures (from the 5th failure: 30 s, doubling, at most 15 min;
  the count survives a restart).
- A `Vault` that holds the database and the lock state together: data commands get a connection
  only while unlocked, otherwise `Locked`. UI preferences (theme, language) stay readable while
  locked (D11).
- Commands for status, setup, unlock, lock, activity, change password and auto-lock settings.
- A setup wizard: Create new or Restore (restore is enabled in Phase 4), base currency, and admin
  password with confirmation.
- An unlock screen with a retry countdown; auto-lock after 5 minutes idle; lock when the app goes
  to the background after a 30 s grace period, paused while a system file picker is open. Both are
  switchable in Settings → Security, which also changes the password.

**Gate:**
- Wrong passwords are rejected and gated commands refuse while the app is locked.
- An interrupted password change cannot leave the app unusable (write a temporary file, then rename).
- Tests cover all of the above.
- Setup, unlock, retry wait, lock on background, idle lock and password change are run on the
  Android emulator (x86_64 debug APK) with screenshots, and Argon2 is timed there.

### Phase 3 result (2026-12-16, accepted)

| Item | Result | Evidence |
|---|---|---|
| Verifier | Argon2id 64 MiB / t=3 / p=1 | PHC string in `access.json`; random salt from getrandom; rehash on unlock when the cost changes (test). Inputs over 1024 bytes are refused without hashing. |
| `access.json` | Atomic, device-local | Temporary file → fsync → rename; a leftover temporary file is removed at start; a damaged file is moved aside and setup runs again (tests). It sits next to `cuneva.db`, never inside it (emulator: `./cuneva.db`, `./access.json`). |
| Lock gating | **All data commands** | `Vault::conn()` returns `Locked` unless unlocked; the 48 ledger and planning commands use it unchanged. Settings use `prefs_conn()`. Source checks keep data commands off the ungated connections. Emulator: `account_list` refused before setup and while locked, allowed when unlocked; `kv_load` allowed while locked. |
| Retry waits | 30 s → 15 min, kept | From the 5th wrong password; the right password is refused during the wait; the count survives a restart (Rust tests and emulator). |
| Auto-lock | Idle 5 min, background 30 s | Rust expires idle sessions by wall clock; the UI checks every 10 s and reports activity at most every 20 s. Background lock rechecks on return and is paused during a system file picker (Vitest). Emulator: 5 s in the background stayed unlocked; 35 s locked; a 1-minute idle setting locked after 70 s. |
| Password change | Done | Needs the current password; written atomically; the old one is refused afterwards, the new one works after a restart (Rust tests and emulator). Recorded in `audit_log`. |
| UI | Setup wizard, unlock, Settings → Security | No horizontal overflow and no console errors at 375 px in the browser preview; screens checked on the emulator. |
| Argon2 timing (emulator, x86_64 debug APK) | hash 451–904 ms, verify 346–971 ms | `argon2id … took N ms` lines from logcat, 14 samples. Debug build with `opt-level = 3` for argon2 and blake2. |
| Emulator run | **24/24 pass** | Android 17 x86_64 in the `android-emulator` container, driven through the WebView DevTools socket and adb; 9 screenshots (local, `test-results/phase3-emulator/`, not committed). |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 9 files / 272 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 71 tests |

**Not run in Phase 3:**
- On the emulator, the file picker was not opened, so "choosing a file does not lock the app" is
  covered only by Vitest. Nothing in Phase 3 opens a picker yet; Phase 4's manual test covers it
  (done: see the Phase 4 result).
- No real phone (ARM64) run; Argon2 on a phone may be slower or faster than on the emulator.
- `bun run a11y:check` (waits for Phase 9) and `bun run smoke:native` (Linux; dropped with the
  Android-only scope).
- Restore from a backup in the wizard is shown but disabled until Phase 4.
- Rust does not push a lock event to the UI. The UI learns of a lock from a `Locked` error or
  by re-reading the status when the app returns to the foreground, which covers both the idle
  and background cases tested above.

## Phase 4 — Portable backup and restore
**Work:**
- `.cunevabak` export: `VACUUM INTO`, integrity check, SHA-256, manifest, ZIP.
- Restore pipeline: stage → validate → safety backup → atomic swap → migrate → roll back on failure.
- Open and save through the Storage Access Framework (`content://`).
- Automatic daily backups in app-private storage, keeping 7, plus safety backups, and a reminder
  to export a copy (D8). Optional encryption with a separate backup password (D5, brought in
  during Phase 4).
- **Fresh-install restore** forces a new admin password. Restore on an existing install requires
  the current password.
- Backup history UI. A warning before backups are made unencrypted.

**Gate:**
- Rust tests: the round trip is lossless; the app rejects a corrupt ZIP, a bad checksum, a foreign
  SQLite file, a newer schema, and a truncated file.
- A restore that fails partway leaves the original data intact.
- Fresh-install restore sets the new password and rejects the old one.
- **Golden fixture:** a `.cunevabak` made in the Linux test container is committed and restored in
  tests.
- Manual: export on the emulator → clear the app's data → restore with a new password, with
  matching counts and balances; and the golden fixture restored on the emulator.

### Phase 4 result (2026-12-16, accepted 2026-12-17)

| Item | Result | Evidence |
|---|---|---|
| `.cunevabak` export | Done | `VACUUM INTO` snapshot → `integrity_check` → SHA-256 → `manifest.json` (the §5 keys, nothing else) → ZIP with exactly `manifest.json` and `data.sqlite` (Deflate). Written to a work folder, then copied to the place the user picked. |
| Validation | Done | Format name and version, exactly two entries, size limits (1 GiB file, 2 GiB data), SHA-256, `integrity_check`, the 17 required tables, schema ≤ the app's ("update the app first"), manifest schema and `db_id` match the data, no broken references. |
| Restore pipeline | Atomic, rolls back | Safety backup (when there is data) → checkpoint and close → rename `cuneva.db` → `cuneva.db.restore-old`, staged file → `cuneva.db` → reopen and migrate. Any failure puts the old file back and reopens it. A restore cut off between the renames is repaired at the next start. |
| Password rules | Done | Fresh install: the new password is checked first and set after the restore (the old one never works). Existing install: the current password is asked again; wrong tries count and wait as on the unlock screen; the password stays. |
| Files from the picker | `content://` read and written in Rust | The picker's URI goes to Rust, which opens it through the fs plugin (`FsExt::open` → file descriptor), so backups never cross the IPC bridge as bytes. Other locations are refused: on Android only `content://`, elsewhere absolute paths outside the app's data folder. No extension filter on Android, where it would hide the file. |
| Encryption (D5) | Done, a switch | Set a backup password once (twice, at least 8 characters); Argon2id (64 MiB, 3 passes, 1 lane) makes an X25519 key pair and only the public key, salt and cost go to `backups/state.json`. Every backup made while the switch is on (export, automatic, safety, "Save a copy" of a plain kept one) is sealed with ephemeral X25519 + HKDF-SHA256 + XChaCha20-Poly1305 in 64 KiB STREAM chunks with the header as associated data (PROJECT_SHEET §5). Off needs a one-time "anyone with the file can read it" tick; back on reuses the password; "Change backup password" affects later backups only. Restore asks the backup password first; a wrong one is told apart from a damaged file. The first export or turning on automatic backups asks for the choice first. |
| Automatic and safety backups | Done | Automatic backups are a switch, off by default. `backups/auto` (one after unlock when the last is 24 h old, keep 7) and `backups/safety` (before each restore, keep 3) in app-private storage. Unfinished work folders are removed at start. |
| Export reminder | Done | When there is data and no export in 30 days: a banner on the Backup page and one toast per app start elsewhere. |
| UI | Backup page, wizard restore | Backup page: settings (Encrypt backups, Change backup password, Automatic daily backups), export (Encrypted / Not encrypted badge), restore from a file (backup password if encrypted, summary, admin password), backups on this device (Encrypted badge, restore, save a copy). Setup wizard: Restore from a backup → backup password if encrypted → summary → new password. After a restore the app reloads and says what it restored; the export reminder waits so it does not cover that, and its toast closes when the Backup page opens (the page shows it as a banner). A file that is not a backup gets one plain sentence (details only in the log), and old error toasts close when a new file is chosen. |
| Golden fixtures | Committed | `src-tauri/tests/fixtures/golden-v1.cunevabak` (17,445 bytes), made in the Linux container by the ignored test `make_golden_fixture`; `golden_fixture_restores` checks counts, balances and Unicode text. `golden-v1-encrypted.cunevabak` (17,585 bytes: 124-byte header + the same ZIP + one 16-byte tag), made by the ignored `make_golden_encrypted_fixture` with the backup password "golden backup password"; a test checks it opens only with that password and decrypts to the plain fixture byte for byte. |
| New crates | 7 direct, 19 packages | `zip` 9.9.0 (Deflate only), `sha2` 0.11.3 (already in the lock), `flate2` 1.1.11 with `rust_backend` (already in the lock; named because Android had no Deflate backend); for encryption `x25519-dalek` 3.0.0, `hkdf` 0.13.0, `chacha20poly1305` 0.11.0, `zeroize` 1.9.2 (already in the lock). `Cargo.lock` 464 → 483. |
| Emulator run | **46/46 pass** | Android 17 x86_64 in the `android-emulator` container (capped at 7 GB, inside the 20 GB WSL limit), driven through DevTools and adb, with the system picker driven by uiautomator: automatic backups off by default and none made; the first export asks for the choice; backup password set; the exported file starts with the `CUNEVA-ENCRYPTED` magic; `state.json` holds the public key and not the password; the app stayed unlocked while the picker was open; `pm clear` → the wizard asks the backup password (wrong one refused, nothing shown before it) → summary → new admin password → balances, counts and Unicode match, old password refused, the reminder did not cover the restored message; automatic backups switched on → an encrypted automatic backup; a damaged file refused in plain words with no ZIP detail; the encrypted golden fixture refused with another backup password, then restored over existing data (wrong admin password refused) with matching balances and an encrypted safety backup kept; no leftovers. **Argon2id key step on the emulator: 189–909 ms** (16 timings over two runs; the second run, on the final build, 228–623 ms). 13 screenshots (local, `test-results/phase4-emulator/`, not committed). |
| Emulator run, unencrypted | **44/44 pass** | Same container and final build (`test-results/phase4-plain.ts`): "Continue without encryption" stays disabled until the tick; no backup password is asked; "Backup saved" and a "Not encrypted" badge; the file is a plain ZIP and `state.json` holds no key; `pm clear` → the wizard shows the summary straight away (Encrypted: No) → new admin password → balances, counts and Unicode match, old password refused; encryption switched off in the UI ("Stop encrypting backups?", blocked until the tick); automatic backups on → an unencrypted automatic backup after unlock, and no second one that day; the plain golden fixture goes straight to the confirmation, a wrong admin password is refused, balances match and an unencrypted safety backup is kept; no Encrypted badges; no leftovers. 8 screenshots (local, `test-results/phase4-plain/`). |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 10 files / 289 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 107 tests (2 ignored: the fixture generators) |

**Not run in Phase 4:**
- No real phone (ARM64); the phone ↔ emulator restore matrix is a Phase 8 gate item.
- The Argon2id timing comes from an x86_64 emulator on a desktop CPU, not a phone; a mid-range
  phone may be slower.
- Restoring a backup kept on the device ("Restore" in the list), "Save a copy" and "Change backup
  password" are covered by Rust and Vitest tests, not by the emulator runs.
- Automatic backups are made after unlocking, not on a timer: Android gives an app no background
  scheduler without WorkManager, so a device that is never unlocked gets none.

## Phase 5 — Accounts, transactions, categories, import
**Work:**
- Accounts: list, detail, archive, net worth.
- Transaction register: a virtualized card list (two columns on tablets); transfers; splits;
  cleared and reconciled; search and filters; bulk edit.
- Day, week and month views.
- Quick-add button with an amount pad. Choosing a payee fills in its usual category.
  (No keyboard-first register or command palette in v1.0, D9.)
- Ledger-integrity triggers: split sums, transfer pairs.
- Category, payee and tag management, including payee merge.
- Import: CSV (mapping saved per account), OFX/QFX, QIF, CAMT.053 and MT940 (D18). International
  date and number formats, text encodings and currency checks; preview, duplicate detection, undo
  by batch.
- Export: CSV, XLSX and JSON.

**Gate:**
- Component and Rust tests pass.
- 10,000 transactions stay responsive on the emulator (measured).
- Import fixtures for CSV, OFX/QFX, QIF, CAMT.053 and MT940 give exact counts and amounts.
- The triggers reject bad splits and bad transfers.
- Exported XLSX and JSON files read back correctly.

### Phase 5 result (2026-12-17)

| Item | Result | Evidence |
|---|---|---|
| Migration 0002 | Additive | `import_ref` column and index on `transactions`; `import_batches` rebuilt to allow the sources csv, ofx, qif, camt053 and mt940 (foreign keys off for the rebuild, then `foreign_key_check`); `import_mappings` (CSV mapping per account); the date indexes become `(date, id)` and `(account_id, date, id)` so the keyset pages need no temporary sort. Nothing is dropped or renamed. |
| Golden fixtures | v1 still restores; **v2 added** | `golden-v2.cunevabak` (19,478 bytes, schema 2) holds an import, its batch, refs and saved mapping; the test restores it and a re-import of the same statement finds 0 new and 6 already imported. The v1 plain and encrypted fixtures restore and migrate as before. |
| Accounts | Done | List with net worth per currency (assets minus liabilities), budget and off-budget sections, archived toggle; detail page with balance, cleared balance and register; create, edit, archive, restore, delete (refused with transactions); reconcile against a statement balance (refused with the difference when the cleared balance does not match; locks the cleared rows). |
| Register | Done | Virtual card list (`@tanstack/vue-virtual`, D14) on the page scroller, two columns at 768 px and wider; keyset pages of 200; totals from one SQL summary query; all / day / week / month views with previous and next; search (150 ms pause), filters (account, category, payee, tag, cleared, dates, amounts); select mode with bulk edit (category, payee, cleared state, tags) and bulk delete; export of what is shown. A refresh keeps the current rows on screen; the spinner is for the first load only. |
| Quick-add and editor | Done | Floating + button with an amount pad; expense, income or transfer; payee typed or picked, and a known payee fills in its usual category (its default, else its most used one among the last 50); splits with a running remainder; tags; cleared state; delete. Converting a plain transaction into a transfer or back is not offered (delete and re-enter). |
| Triggers | Hold on every new path | Bulk update, bulk delete, reconcile, payee merge, import commit and undo go through the same tables and triggers; Rust tests show bad split sums, one-sided transfers, same-account transfers and edits to reconciled rows are refused, and `ledger_violations` stays empty after each path. |
| Categories, payees, tags | Done | Groups and categories (create, rename, hide, delete), tags; payees with usual category, delete, and merge (its transactions, schedules and rules move to the kept payee). |
| Import (D13, D15, D18) | CSV, OFX/QFX, QIF, CAMT.053, MT940 | Format, encoding (UTF-8 with or without BOM, UTF-16 by BOM, Windows-1252 fallback), separator (comma, semicolon, tab, pipe), date order and decimal mark are detected and shown, and each can be changed. Numbers `1,234.56`, `1.234,56`, `1 234,56` (NBSP, narrow NBSP), `1'234.56`; negatives as `-1,00`, `1,00-`, `(1.00)` or DR/CR; symbols and codes stripped; more decimals than the currency allows are refused. A statement in another currency than the account is refused; foreign rows are flagged. Bad lines are skipped one by one with a reason. Sure duplicate: same `import_ref`; possible duplicate: same amount within ±3 days, left out unless chosen. One SQL transaction per import; undo by batch asks again when rows are reconciled. CAMT.053 is read with `quick-xml` (already in the lock through Tauri). Files are read in Rust from the picker's `content://` URI, capped at 20 MiB. |
| Import fixtures | **Exact** | 8 committed fixtures in `src-tauri/tests/fixtures/import/` (kept byte for byte by `.gitattributes`): Indian bank CSV (6 rows, 3 skipped), German CSV in Windows-1252, French CSV in UTF-16, US OFX in USD, Indian card QFX, Quicken QIF, SEPA CAMT.053 in EUR (1 skipped), MT940 in EUR. Each test checks the count, money in and money out to the paisa or cent, re-import as duplicates and undo. |
| Export (D12) | CSV, XLSX, JSON | CSV (RFC 4180, cells starting with `= + - @` guarded) and XLSX (hand-written on `zip`) have one row per ledger line, so a split gives one row per part; JSON keeps splits nested. Read back in Rust tests (XLSX with `calamine`, a dev-dependency) and on the emulator. Written in Rust to the place the user picks. |
| Speed (D16) in Rust | Indexed | `EXPLAIN QUERY PLAN` test: the register queries use the `(date, id)` indexes and no temporary sort. Ignored timing test on 10,000 rows (debug build): first page 0.8 ms, account page 0.6 ms, search 5.8 ms, summary 5.5 ms. |
| Emulator run | **33/35 pass** | Android 17 x86_64 debug APK in the `android-emulator` container (capped at 7 GB), driven through DevTools, adb and uiautomator (`test-results/phase5-emulator.ts`). 10,000 transactions over three accounts. **First rows: 72–247 ms** (median of 6 about 130 ms; target 500). **Search: 187–203 ms** including the 150 ms pause (target 300); queries alone 8–20 ms. Quick-add through the pad; transfer; split; bad split and same-account transfer refused; bulk edit; reconcile (wrong balance refused with the difference); `in-bank.csv` picked in the system picker → preview 6 new and 3 skipped → imported, amounts exact → undone through the confirmation dialog; CSV, XLSX and JSON saved through the system dialog and read back (10,004 transactions; 10,005 rows in CSV and XLSX because of one split); rotation keeps the page; two columns at tablet width; no WebView errors. 9 screenshots (local, `test-results/phase5-emulator/`, not committed). |
| Scrolling (D16) | **Not verified** | Target 50 fps. The emulator draws in software (swiftshader): a static page with no app code reached 38 fps with about 66% janky frames, so 50 fps cannot be shown here. The register measured 31–35 fps over two runs with touch swipes and kept about 32 rows in the page after scrolling 20,000 px. Moved to the real-phone check in Phase 8. |
| Fixed during the run | 3 | The shared confirmation dialog answered "no" to every confirmation (the action button closed the dialog before its click was seen; from the starter, now covered by a test that clicks the real buttons). Picked files showed the folder path (`raw:/storage/…/in-bank.csv`); now only the file name. Search hid the list and totals while loading; now the rows stay on screen. |
| New packages | 3 crates, 1 npm | `csv` 1.4.0 (+ `csv-core`), `quick-xml` 0.42.0 (already in the lock), `calamine` 0.40.0 (dev only); `Cargo.lock` 483 → 497. `@tanstack/vue-virtual` 3.13.60. |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 12 files / 310 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 156 tests (3 ignored: two fixture generators and the timing test) |

**Not run in Phase 5:**
- Scrolling at 50 fps is unverified (software-rendered emulator); first rows and search were
  measured on a debug build, which is slower than release.
- No real phone (ARM64). Phase 8 adds a speed check on one.
- On the emulator, only the Indian CSV went through the system picker; the other seven formats are
  covered by Rust fixture tests. Category, payee and tag screens, payee merge, the day, week and
  month views and the CSV column mapping screen are covered by Rust and Vitest tests and the
  browser preview, not by the emulator run.
- Import fixtures are made by hand in each bank's published layout; no real bank files were
  supplied, so a bank's variant of a format may still need a fix.

## Phase 6 — Rules and schedules
**Work:**
- Rules engine (ordered conditions and actions) applied on create and import, with a match
  preview and retroactive apply.
- Schedules: recurring templates, upcoming list, post or skip, auto-post on open, dashboard widget.
- Local alerts through the notification plugin, each switchable: a bill due in N days, an
  overdue scheduled item. Budget-threshold alerts at 80% and 100% are wired in Phase 7.

**Gate:** Rule matching and schedule date math are unit-tested, including month-end, leap year
and timezone edge cases.

### Phase 6 result (2026-12-19)

| Item | Result | Evidence |
|---|---|---|
| Migration | None | Rules and schedules use the Phase 2 tables. Weekend shift and amount direction are optional JSON fields. The last auto-post date is a settings key. |
| Rules engine (D19) | Done | `services/rules.rs`. Steps: payee rules, then category and tag rules matched against the cleaned payee, then the payee's usual category. First rule wins a field; tags add up; fill-empty on entry, import and auto-post. Amount conditions with direction (money out / in); "between" is two conditions. |
| Match preview and apply | Done | Live count while editing, months affected, hidden-rule ("shadowed") warning. Apply skips reconciled rows, transfers and splits, defaults to fill-empty, makes a safety backup first, and writes an audit row. |
| Rules on import (D17) | Done | Preview shows the rule and its changes per row; a rule's payee replaces the bank text; the import result counts rule changes. All 8 fixtures keep exact totals with rules on. |
| Schedule dates (D21) | Done | `services/recurrence.rs`: k-th step from the start (no drift), month-end clamp, last day, Feb 29, end date included, weekend shift, catch-up cap 366. The same JSON cases run in `cargo test` and Vitest. |
| Upcoming, post, skip | Done | Post opens a filled-in sheet (amount, date, notes) and saves only on Post; posted rows are uncleared; a date is never posted twice. Dashboard Upcoming card; overdue banner. |
| Auto-post | Done | After unlock, per schedule in its own transaction. Clock set back → nothing posted; more than 45 days → asks first. |
| Alerts (D20) | Done, one limit | Bill due N days before, overdue the day after (not for auto-post), "not opened for 14 days" reminder. 09:00 local, inexact and allowed while idle (no exact-alarm permission); Android may deliver up to an hour later. Private on the lock screen, no names or amounts unless "Show details" (with a warning). Permission asked from Settings or after the first schedule, never at first run. Scheduled with the plugin's `batch` command so `cancelAll` removes stale alerts. **After a reboot the alerts are gone until Cuneva is opened**: the plugin's restore (2.8.1) saves `null` for each alert, so its boot receiver restores nothing. |
| Today | Phone's date | The frontend sends its local date; Rust accepts it within ±1 day of UTC. Vitest covers Asia/Kolkata, Pacific/Kiritimati, Pacific/Pago_Pago and a Europe/Berlin DST change. |
| Permissions | 8, Android only | `capabilities/mobile.json`: is-permission-granted, permission-state, request-permission, batch, cancel, create-channel, list-channels, register-listener. The plugin's library adds POST_NOTIFICATIONS, RECEIVE_BOOT_COMPLETED and WAKE_LOCK to the merged manifest. No manifest edits by Cuneva. |
| Emulator run | **36/36 pass** | Android 17 x86_64 debug APK in the `android-emulator` container (7 GB cap), `test-results/phase6-emulator.ts`: rule fills a new transaction; preview 3 matched / 2 to change; apply with a safety backup; fresh install has not asked → Settings asks → Android's dialog → granted; 10 alarms set; bill-due alert delivered in its window, private, no name or amount; reboot → 0 alarms until Cuneva is opened → 3 alarms; overdue alert delivered in forced deep idle (Doze); auto-post after unlock; overdue banner; clock set back posts nothing; 60-day gap asks first; revoked permission → Settings offers to allow it; no WebView errors. 7 screenshots (local, `test-results/phase6-emulator/`, not committed). |
| Found and fixed on the emulator | 2 | Allowing notifications set no alerts until the next schedule change or unlock (now at once). Alerts went through `sendNotification`, which registers nothing, so `cancelAll` could not remove alerts for a deleted schedule (now `batch`). |
| New packages | 1 npm | `@tauri-apps/plugin-notification` 2.8.1 (the JS side of a plugin already in `Cargo.lock`). |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 13 files / 369 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 197 tests (3 ignored, as before) |

**Not run in Phase 6:**
- The emulator's time-zone switch did not take effect (it stayed in UTC), so UTC+14 and DST are
  covered by Vitest and Rust tests only, not on a device.
- No real phone (ARM64); OEM battery savers that delay or drop alarms are a Phase 8 check.
- Restoring alerts after a reboot needs a boot receiver of Cuneva's own (native code and a
  manifest entry); planned in Phase 8.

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
- Trim CI and the other pipelines (`.github/workflows`, `scripts`, Docker images) to what Cuneva needs: Android only, Bun only, the seven checks, the release gate and tagging. Drop desktop, Windows and Linux jobs and steps that duplicate each other. Planned and approved with the Phase 7 plan; nothing changes before that.

**Gate:** Budget math matches hand-computed fixtures. Reports match SQL totals. Charts render on
mobile. Currency tests cover the cases below.
- Rounding: $50 × 83.20 = ₹4,160.00; ¥ with 0 decimals; KWD with 3.
- A rate change affects only later dates.
- A transfer between currencies balances on both sides.

### Phase 7 result (2026-12-20)

| Item | Result | Evidence |
|---|---|---|
| Migration 0003 (D25) | Done | `ledger_violations` rebuilt with a `transfer_fx` check: the receiving side's amount sent, currency and rate must match the sending side. Schema 3. A Rust test tampers with each field and is refused. Golden v3 fixture made in the Linux container; v1, v2 and v3 restore. |
| Envelope budget (D22) | Done | `services/budget.rs` (pure) and `src/lib/budget.ts` run the same 10 hand-computed cases (`budget-cases.json`): rollover on and off, overspending, carried To budget, assignments to unlisted categories, money conserved. Month view in INR, copy last month (fills only empty categories). |
| Exchange rates (D23) | Done | Rate in effect: saved, inverted or through INR, dated by the older rate. No rate → left out and counted, with a link to add one. Settings › Currency: switch on, history, add, delete. |
| Rate import | Done | List, RBI (per 1 or per 100, YEN = JPY per 100) and ECB (cross through EUR) CSV layouts; preview with new / replaces / same counts; one transaction with an audit row. 3 synthetic fixtures. Android app only (the browser preview has no parser). |
| Foreign amounts | Done | Editor: currency picker, rate prefilled from the rate in effect on the date, live INR preview, both amounts saved; transfers between currencies by rate or amount received. |
| Reports | Done | `repo/reports.rs`: income and expense equal the transaction summary (test `reports_match_sql_totals`), spending by category, trends, net worth at month ends at each date's rate. ECharts: spending, income vs expense, cash flow, net worth, trends; PNG and CSV export. |
| Indian grouping (D24) | Done | `formatIndian` for INR everywhere through `formatMoney`; compact axis labels (K, L, Cr). |
| Dashboard | Done | To budget, net worth, income and spending this month, nearly or over spent categories, Upcoming, recent transactions. |
| Budget alerts | Done | 80% and 100% once per category and month, remembered on the phone; private, no category or amount unless "Show details". Sent with the plugin's `notify`, which the plugin does not store, so setting the schedule alerts again (`cancelAll`) keeps them. Checked after unlock and after each change; one new permission, `notification:allow-notify` (9 in all). |
| Currency gate cases | **Pass** | $50 × 83.20 = ₹4,160.00; ¥1,500 × 0.5575 = ₹836.25; KWD 12.345 × 271.5 = ₹3,351.67 (half-even); a rate change affects only later dates; a transfer between currencies balances on both sides. In `cargo test`, Vitest and on the emulator. |
| CI trim | Done | `ci.yml`: frontend job and one Linux Rust job (fmt, clippy, tests), no Windows or macOS runners, no desktop compile. `release.yml`: no desktop job or desktop signing secrets; the release requires the APK and AAB. `release-tag.yml` passes only the 4 Android secrets. The Phase 5 workflow tests now check the Android-only shape. Not run on GitHub (no push). |
| Emulator run | **38/38 pass** | Android 17 x86_64 debug APK in the `android-emulator` container (7 GB cap), `test-results/phase7-emulator.ts`: gate currency cases through IPC; budget month; 80% alert, private, no name; 100% alert once, 80% not repeated; no repeat after another unlock; Budget, Reports (all 5 charts drawn), Dashboard and Currency pages with no horizontal overflow; report income equals the SQL summary; no WebView errors. 8 screenshots (local, `test-results/phase7-emulator/`, not committed). |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 14 files / 392 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 215 tests (3 ignored, as before) |

**Not run in Phase 7:**
- Rate import from a real RBI or ECB download: the fixtures follow their layouts with synthetic
  values. Picking a rate file through the system picker on the emulator was not exercised; the
  import commands were tested in Rust.
- The foreign-amount and transfer-rate fields of the editor were checked through typecheck and the
  IPC commands, not by typing in them on the emulator. PNG and CSV export were not saved on the
  emulator.
- The workflows were not run on GitHub.
- As agreed in the Phase 7 plan, only `.github/workflows` was trimmed. The `windows-cross` image, the
  desktop smoke harness and the desktop names in the bundle and release scripts go in Phase 8.
- No real phone (ARM64).

## Phase 8 — Android packaging and device verification (all in Docker)
**Work:**
- Bundle config for Android only (APK and AAB). Remove the desktop parts inherited from the
  starter: the system tray and its commands, `capabilities/desktop.json`, the `windows-cross`
  Dockerfile and Compose service, desktop bundle targets in `tauri.conf.json`, Linux and Windows
  names in the bundle and release scripts, and the desktop WebDriver smoke and a11y harness
  (replaced by runs on the emulator).
- A `bun run build:android` helper that builds in Docker.
- Android manifest edits: `allowBackup=false`; no `INTERNET` permission in release (spike (d));
  remove `ACCESS_LOCAL_NETWORK`.
- Signing: Android keystore from a git-ignored file or environment variables.
- Restore schedule alerts after a phone restart without opening the app: a small boot receiver of
  Cuneva's own (Kotlin, registered in the manifest for `BOOT_COMPLETED`) that sets the saved alerts
  again. The notification plugin's own restore (2.8.1) saves `null` for each alert and restores
  nothing (found in Phase 6). Checked on the emulator with `adb reboot` and on the real phone.
- Excel (XLSX) export on the Reports page, next to PNG and CSV (asked for at the Phase 7 gate). A
  Rust command `report_export` runs the report and writes the view on screen as a one-sheet
  workbook to a place the user picks, with the existing writer (`export/xlsx.rs`): amounts as
  numbers with the currency's decimals, dates as Excel dates, an audit row. Its own `allow-*`
  permission. Disabled in the browser preview. A Rust test reads each view back with `calamine`
  and compares it with the report totals; one file is saved through the Android picker on the
  emulator. To decide when planning Phase 8: the view on screen only (default, like CSV), or one
  workbook with all five views as sheets (needs a multi-sheet writer).
- The starter's GitHub Actions workflows stay in the repo, trimmed to checks and Android, but are
  not run until you create a repo and approve a push.

**Gate:**
- Android APK and AAB come out of Docker with correct names and checksums.
- Checks and tests run in the Linux container.
- Android: the emulator runs in the `android-emulator` container.
- The restore matrix (emulator ↔ phone, golden fixture → Android) is recorded with evidence.
- Speed on a real ARM64 phone with 10,000 transactions (D16): first rows under 500 ms, search
  under 300 ms and scrolling at 50 fps or better, measured on a release build.
- A report saved as Excel opens with numbers and dates as typed cells and totals that match the
  report.
- Anything not verified is listed.

### Phase 8 result (2026-12-20)

| Item | Result | Evidence |
|---|---|---|
| Desktop parts removed | Done | Tray, `system.rs`, `desktop.json`, the `tray-icon` feature, desktop bundle settings and icons, the `windows-cross` image and Compose service, the `-Windows` switch, desktop release names and the WebDriver smoke and a11y harness are gone; the two stale tray permission files were removed. On the emulator `tray_available` and `tray_menu_action` are refused. |
| CI and pipelines | Android only | `ci.yml`: Bun checks, one Linux Rust job (fmt, clippy, test) and the Android debug APK; the desktop `appindicator` package is gone. Release workflows build Android only (since Phase 7). Not run on GitHub. |
| `bun run build:android` | Done | Release: `tauri android build --apk --aab --target aarch64` (Rust 3 m 02 s at 4 jobs) → `Cuneva_0.1.0_arm64-v8a_unsigned.apk` (21.53 MiB) and `…_unsigned.aab` (8.54 MiB), `SHA256SUMS.txt` (`sha256sum -c` OK) and `release-manifest.json`. Debug: `Cuneva_0.1.0_x86_64_debug.apk`. |
| Release manifest | Pass | `aapt2` on the release APK: permissions only `RECEIVE_BOOT_COMPLETED`, `WAKE_LOCK`, `POST_NOTIFICATIONS` and the AndroidX dynamic-receiver permission; **no `INTERNET`, no `ACCESS_LOCAL_NETWORK`**; `allowBackup=false`, `fullBackupContent=false`, `dataExtractionRules`, `usesCleartextTraffic=false`; Cuneva's two receivers not exported; no Android TV entries; only `lib/arm64-v8a`. |
| Signing | Pass (throwaway key) | Release built with a 2-day throwaway PKCS12 key through the `ANDROID_KEYSTORE_*` variables (key in git-ignored `test-results/`, never committed): `apksigner verify` passes (v2 scheme, DN `CN=Cuneva throwaway test key`), `jarsigner -verify` on the AAB "jar verified", names lose `_unsigned`, manifest says signed. |
| Alerts after a restart | **Pass** (emulator) | Before: plan generation 2 with 3 alerts, 3 plugin alarms. After `adb reboot`, app not opened: 3 alarms to `AlertReceiver`; with the clock moved to the alert window, "A bill is due in 3 days" arrived (private, no name or amount). Opening the app saved generation 3; the overdue alert then arrived **once** (the boot alarm stayed silent). No receiver crash in logcat. |
| Excel report export | Pass | Rust: `report_views_read_back_with_calamine` reads all five views back (typed numbers and dates, totals equal the report). Emulator: Reports → Excel → system dialog → `cuneva-spending-2026-07-01-to-2026-12-19.xlsx` (2,243 bytes, a workbook with `sheet1.xml`), "Excel file saved" shown. |
| Restore matrix, golden → Android | **Pass** (emulator) | Through the system picker on a debug install: `golden-v1` (3 accounts, 6 transactions), `golden-v1-encrypted` (backup password, 6), `golden-v2` (12), `golden-v3` (14); each confirmation, restore, reload and count matched. |
| `bun run emulator:check` | **Pass** | 49/49 checks: setup through the real screens, IPC smoke, the setup and unlock screens and 20 routes at phone (411 dp) and tablet (800 dp) size, no overflow, no errors; axe-core WCAG 2.1 A/AA in light and dark: 0 findings. It first found a contrast problem on the setup screen's hint text (4.45:1), fixed. |
| Checks in Docker | **All pass** | lint, typecheck, Vitest 15 files / 393 tests, build, `cargo fmt --check`, clippy `-D warnings`, `cargo test` 220 tests (3 ignored, as before) |

**Not run in Phase 8:**
- **No real ARM64 phone:** the restore matrix between emulator and phone, the speed targets (D16)
  on a release build, battery saver and alerts after a phone restart on a real device are not
  verified. The release APK was not installed anywhere (the emulator is x86_64).
- The XLSX file was checked by its structure on the emulator and by calamine in Rust, not opened
  in Excel or another spreadsheet app.
- The workflows were not run on GitHub.
- The old `cuneva-windows-cross` images and the `cargo-target-windows` and `xwin-cache` volumes are
  still on this PC; deleting them needs the owner's OK.

## Phase 9 — Quality, docs and the first release (1.2.0)

**Work:** Accessibility pass, error and empty states, a performance check, a no-network check,
README and user guide (backup, restore, password reset), CHANGELOG, `docs/` refresh, and the
release PR `chore(release): v1.0.0` (released as v1.2.0, see the result). **Name clearance (D1):** search the IP India and USPTO registers, Google Play and the domain for "Cuneva"
before tagging the release (see PROJECT_SHEET §10).
**Gate:** The definition of done in PROJECT_SHEET §8 is met with evidence. The release PR is ready
for `APPROVE PR`.

### Phase 9 result (2026-12-20)

| Item | Result | Evidence |
|---|---|---|
| Placeholder pages | Fixed | Settings › Data was still "Coming in Phase 4"; it now says where the data is, links to Backup and Import, and explains erasing with Android's Clear storage. A "(Phase 7)" hint in the account dialog is gone. `phase9.test.ts` keeps placeholders out of pages. |
| Error, loading and empty states | Fixed | Every page reviewed. Categories, Payees and the account page spun forever when the ledger failed to load; they now show the error with Try again (tests mount each page with a failing ledger). |
| Accessibility | Pass | `emulator:check` 49/49: 20 routes × phone and tablet × light and dark, **0 axe findings**. Keyboard on the tablet layout (1600×2560, 320 dpi) over 8 pages: Tab starts at "Skip to content", 8–45 stops per page, every stop visible, named and with a focus ring, in page order; no positive `tabindex`; the skip link moves focus to the content; a dialog keeps focus inside and Escape returns it to its button. |
| Lock after a display change | **Fixed** | Changing the display density (Android's display size or font size) recreated the activity; the old, hidden page kept running and its background-lock timer locked the app 30 s later while it was in use. The activity now handles `density` and `fontScale` itself; on the emulator a density change no longer replaces the page and the app stays unlocked (rotation was already fine). |
| Errors after a setup restore | **Fixed** | The wizard switched the store to "unlocked" before reloading, which started the unlock work; its replies landed in the reloading page as `runCallback` errors. The store now leaves the state to the reloaded page; 0 WebView errors in the restore run. |
| Speed (D16) | Pass (emulator) | Debug APK (1.0.0 build, same code), 10,001 transactions, same method as Phase 5: **first rows median 383 ms** (230–610, target 500); **search 230–298 ms** including the 150 ms pause (target 300). Release build on a real phone not measured. |
| No network (definition of done) | Pass | CSP: `fetch`, an image and a WebSocket to another host are refused in the page. Capabilities unchanged since Phase 8 (least privilege). Release APK (1.0.0 and 1.2.0): no `INTERNET` permission (`aapt2` and `dumpsys package`), the process is not in the `inet` group, and the kernel's per-uid counters show **0 bytes** for its uid over the whole release run. On the first install of a new APK, Google Play Protect (a system service) downloads about 2.9 MB tagged to the new uid; that happens once per APK, not while the app runs, and a repeat run of the same APK shows 0. The debug build keeps `INTERNET` for the dev server; there, WebView itself opened one TLS connection to a Google address, not Cuneva's code. |
| Fresh-install restore, new password | Pass | Debug build: 10,001 transactions exported unencrypted through the system dialog → `pm clear` → wizard restore → new password → balances, count, budget and Unicode identical; old password refused, new one unlocks. Release 1.2.0: golden v3 backup restored on a cleared install with a new password; old password refused. |
| Local release test (1.2.0) | Pass (emulator), 20/20 | Signed with a throwaway key (never committed). `Cuneva_1.2.0_arm64-v8a.apk` 21.54 MiB, `.aab` 8.58 MiB, `sha256sum -c` OK, `apksigner` v2 and `jarsigner` verified, manifest marks both signed. On the emulator (arm64 through ARM translation): 0.1.0 release installed and set up → 1.2.0 installed over it (versionCode 1000 → 1002000) → unlock screen with data kept, wrong password refused, the 0.1.0 password unlocks; the menu shows "Version 1.2.0"; not debuggable; no crashes. |
| Name check (D1) | Partly done | PROJECT_SHEET §10: USPTO no CUNEVA marks (CUNOVA, classes include 9 and 42); Google Play no Cuneva app; cuneva.com taken (marketplace), cuneva.app taken, cuneva.in free. **IP India not checked**: the old register returned 503 and the new portal needs a signed-in account. |
| Docs | Done | `docs/user-guide.md` (first start, backups, restore, forgotten passwords), README status and features, CHANGELOG (`[1.2.0] - 2026-12-20`), `docs/` refreshed. Starter leftovers removed: the eight demo screenshots in `docs/screenshots/`, four unused form widgets (date picker, date range picker, file drop zone, multi-select), `useNativeAction`, `utils/time` and the unused packages `/vue-table`, `vee-validate`, `-validate/zod` and `zod`. README and docs describe only what the app has. |
| Version | 1.2.0 | All version files 1.2.0, Android versionCode 1002000. The GitHub repository keeps the starter's tag `v1.1.0` (on `59281df`), which `release:check` counts as a release, so the owner chose 1.2.0 over deleting the tag. `release:check --release --tag v1.2.0` passes in a clone with that tag; `release:notes` passes. |
| Seven checks | Pass | lint, typecheck, Vitest 15 files / 398 tests, build, `cargo fmt --check`, `clippy -D warnings`, `cargo test` 220 passed, 3 ignored. |

**Not run in Phase 9:**
- Anything on a real ARM64 phone: speed on a release build, scrolling at 50 fps, battery saver,
  alerts after a restart, and restoring between a phone and the emulator.
- IP India trademark search (needs the owner's account).
- The GitHub workflows (nothing pushed yet).

## Milestones

| Milestone | After phase | Outcome |
|---|---|---|
| M1 Foundation | 2 | App shell and data layer |
| M2 Portable and secure | 4 | Lock, setup, backup and restore between Android devices working |
| M3 Usable tracker | 6 | Day-to-day expense tracking with import, rules and schedules |
| M4 Budgeting | 7 | Budgets and reports |
| M5 Release | 9 | Signed Android build (APK and AAB) |

## Risks

| Risk | Mitigation |
|---|---|
| Android `content://` read and write through the Tauri plugins behaves differently from plain paths | Spike (a) in Phase 0 passed. Fallback: a small Rust command using the plugin's file handle. |
| Opening a system file picker sends the app to the background and could trigger the background lock | The lock is paused while a picker is open, and the 30 s grace period covers the rest (Phase 3). |
| Automatic backups live in app-private storage and are deleted on uninstall | The UI reminds the user to export a copy to a location they pick (D8). |
| Argon2 parameters were timed only on x86_64 | Timed again on the emulator in Phase 3, and on a real ARM phone in Phase 8. The parameters are stored with the hash, so they can be lowered without locking anyone out. |
| The Android emulator in Docker needs `/dev/kvm` (WSL 2) | Checked in Phase 0. If it is missing, test on a phone over USB is not possible from Docker; sideload the APK by hand instead. |
| The app lock is not encryption | Documented in the UI and README. Optional encrypted backups after v1.0 (D5). |
| A backup with a newer schema restored into an older app | Refused with a clear message. Migrations only move forward. |
| Users think restore merges two devices | The UI says restore **replaces** the data. Merge is out of scope. |
| Large Docker images (about 5 GB for Android) | Built once and cached in Docker volumes. |
| The emulator draws in software, so scrolling speed cannot be judged there | Phase 5 recorded a static-page baseline next to the register; the 50 fps target is checked on a real phone in Phase 8. |
| Bank files differ from the published formats | Every detected setting can be changed in the preview; bad lines are skipped with a reason; fixtures from real (anonymised) statements are added when the owner supplies them. |
