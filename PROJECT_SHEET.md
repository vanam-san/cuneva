# Project sheet — Cuneva (local-only; Android, Windows and Linux)

Status: **approved 2026-12-15; Phases 0–1 accepted, Phase 2 complete. Scope changed to Android only on 2026-12-16
(D10); Phase 3 accepted 2026-12-16; Phase 4 accepted 2026-12-17; Phase 5 complete 2026-12-17, awaiting acceptance; Phase 6 complete 2026-12-19, awaiting acceptance; Phase 7 complete 2026-12-20; Phase 8 complete 2026-12-20; Phase 9 complete 2026-12-20, awaiting acceptance (version 1.2.0 prepared, not tagged).** Phases are in
[DEVELOPMENT_PHASES.md](DEVELOPMENT_PHASES.md). Agent rules: `AGENTS.md` (inherited from the
starter) plus the global baseline <https://github.com/vanam-san/agents.md/blob/main/AGENTS.md>.

| Field | Requirement |
|---|---|
| Product | **Cuneva**: personal expense tracker and budget, local-only, no server, no account, no telemetry |
| Identifiers | App ID `dev.vanam.cuneva`, crate `cuneva`, data file `cuneva.db`, backup extension `.cunevabak`, release prefix `Cuneva_` |
| Base template | <https://github.com/vanam-san/tauri-vue-starter> (Tauri 2, Rust, Vue 3, TS, Tailwind 4, shadcn-vue, Bun) |
| Platforms | **Android** (arm64-v8a; x86_64 debug for the emulator), phones and tablets; **Windows** and **Linux** (x86_64) since D31. macOS and iOS are out of scope. |
| Storage | One SQLite file (rusqlite, `bundled`, so every device runs the same SQLite version) |
| Portability | A backup made on any Android, Windows or Linux device restores on any other, including a fresh install |
| Access | One optional local **admin** password (Argon2id, D26), app lock and auto-lock |
| Inspiration | Actual Budget (envelope budget, schedules, rules, local-first), Sure (accounts, merchants, tags, CSV mapping, net worth), [fintrack](https://github.com/AshishKapoor/fintrack) (ledger integrity, day/week/month views, keyboard-first register, quick-add with autocomplete, budget and bill alerts, OFX/QIF import, XLSX/JSON export). Ideas only; no code is copied. |
| Initial version | 0.1.0 (pre-release) → 1.2.0 at Phase 9 (first release; 1.2.0 because the starter's `v1.1.0` tag stays on GitHub) |
| Lockfiles | `bun.lock`, `src-tauri/Cargo.lock` |

## 1. Non-negotiables

1. **Local only.** No network calls at runtime. CSP `connect-src` allows only IPC. The OSM map tiles
   and all remote demo content from the starter are removed. Exchange rates are entered by hand.
   Android Auto Backup (`allowBackup`) is off, so the OS does not copy the data to the cloud.
2. **One portable file format.** A `.cunevabak` file made on one device restores on any other
   Android, Windows or Linux device, and on a fresh install of the app.
3. **Password reset by restore.** A fresh install can restore an old backup and set a **new** admin
   password. The old password is never needed and is never inside the file.
4. Money is stored as integer minor units (paise or cents), never as floats.
5. All SQL uses migrations and parameterized queries. No IPC command accepts arbitrary SQL.

## 2. Architecture

```
Vue 3 UI (MobileLayout; a wider layout for tablets)
   │  invoke()  (typed wrappers in src/services/*)
Rust commands (src-tauri/src/commands/*)  ── gated by the Vault (data + AccessState: locked / unlocked)
   │
services/ (budget math, rules engine, schedules, CSV, backup)  ── pure, unit-tested
   │
database/ (migrations, repos)  ──►  app_data_dir/cuneva.db   ← portable data
access/   (admin verifier, auto-lock settings) ──►  app_data_dir/access.json  ← device-local, never exported
backups/  (automatic, safety)  ──►  app_data_dir/backups/*.cunevabak  (app-private storage)
```

- **Data and access are separate.** The SQLite file holds only financial data and preferences.
  The admin password verifier (Argon2id hash, salt, parameters, failed-attempt counter) lives in
  `access.json` next to it. A backup copies only the data, so a restore never brings in an old
  password.
- The starter's showcase (charts gallery, kanban, chat, maps, editors, media, demo auth, native
  playground) is removed. The shell, themes, settings, error boundary, a11y tooling, version
  scripts and release pipeline stay.

## 3. Data model (migration 0001)

IDs are UUIDv7 text, so rows keep their identity across devices. Dates are `YYYY-MM-DD` text.
Timestamps are ISO-8601 UTC.

| Table | Purpose |
|---|---|
| `meta` | `db_id` (UUID made when the file is created), `schema_version`, `created_at`, `created_on_platform` |
| `settings` | Base currency, first day of the week or month, theme, default account for new transactions (its ID only), backup schedule. (Auto-lock settings are device-local, in `access.json`.) |
| `accounts` | name, type (cash, checking, savings, emergency_fund, credit_card, loan, investment, asset, other), currency, on_budget, opening balance, archived |
| `category_groups`, `categories` | Expense and income groups (Actual style), hidden flag, sort order |
| `payees` | Merchant or payee, default category |
| `tags`, `transaction_tags` | Free tags (Sure style) |
| `transactions` | account, date, amount (signed minor units, in the account's currency), payee, category, notes, cleared or reconciled state, `transfer_id` (linked pair), `parent_id` (split children), `schedule_id`, `import_batch_id`. Foreign-currency entry adds `original_amount`, `original_currency` and `fx_rate`. |
| `currencies` | ISO 4217 code, symbol, decimal places, enabled flag. INR is the base currency; others are switched on in Settings. |
| `budget_months` | month, category, assigned amount, rollover flag (envelope budget) |
| `monthly_budget` | optional overall monthly budget: the amount from a month on (0 turns it off), D27 |
| `rules` | Ordered conditions and actions as JSON: payee, notes or amount match → set category, payee or tags |
| `schedules` | Recurring transaction template, RRULE-like frequency, next date, auto-post flag |
| `exchange_rates` | Manual rates from a currency to the base currency, by date |
| `import_batches` | CSV import history, used for undo |
| `audit_log` | Notable actions: restore, import, bulk edit, password change |

**Integrity enforced by the database** (inspired by fintrack's ledger checks). SQLite triggers
refuse to save:
- split children whose sum differs from the parent;
- a transfer pair whose two sides do not match (in amount, or through the rate for transfers
  between currencies);
- a category on a transfer between on-budget accounts.

This covers a malformed restored file as well as bugs.

## 4. Features (v1.0 scope)

| Area | Requirement |
|---|---|
| First run | Choose **Create new** or **Restore from backup**, then set the admin password, or skip it after a warning (D26). Restore also sets a new password, or none. |
| Lock | Unlock screen; manual lock; auto-lock after N minutes idle (default 5); lock when the app goes to the background (on by default, after a 30 s grace period, paused while a system file picker is open; can be switched off); slower retries after repeated failures. |
| Accounts | CRUD, archive, balances per account and in total, net worth (assets minus liabilities), off-budget accounts, an emergency fund that is always off budget (D30) |
| Transactions | CRUD, transfers between accounts, splits, cleared and reconciled state, search, filters (date, account, category, payee, tag, amount), bulk edit and delete. **Day, week and month views.** |
| Fast entry | A floating **quick-add** button with a large amount pad, on phones and tablets. **Choosing a payee fills in its usual category.** (The keyboard-first register and command palette are not in v1.0, D9.) |
| Alerts (local) | Local OS notifications, never email or webhooks: a category reaching 80% or 100% of its budget, a bill due in N days, an overdue scheduled item. Each can be switched off. |
| Categories, payees, tags | CRUD, merge payees, hide categories |
| Budget | Monthly envelope budget: assigned, activity, available, "To budget". Rollover on or off per category. Copy last month. Overspending warnings for categories that have money. An optional overall monthly budget whose leftover carries into the next month (D27). |
| Rules | Auto-categorize new or imported transactions; preview matches; apply to past transactions |
| Schedules | Bills and income that recur; upcoming list; post now or skip; auto-post on app open |
| Reports | Spending by category, income vs. expense, cash flow, net worth over time, trends; date-range filter; export to PNG or CSV |
| Visualizations | Where the money went (income to spending, a Sankey diagram), daily spending calendar, this month against last month and the 3-month average, spending by group and category, top payees, tags, spending by weekday, income sources, account balances by month; period and account filters, compare with the period before; each chart exports to PNG or CSV |
| Dashboard | Up to 10 dashboards the user puts together from key figures, budget, upcoming schedules, recent transactions and every chart of Visualizations and Reports; the first shows this month's spending vs. budget, balances, upcoming schedules and recent transactions (D28) |
| Import and export | Import **CSV** (column mapping saved per account; category, tags and cleared columns; a downloadable template; files exported by Cuneva import back into their own account, without transfers and splits), **OFX/QFX**, **QIF**, **CAMT.053** and **MT940** (D18): international date and number formats, text encodings and currency checks, preview, duplicate detection (D15), rules applied (Phase 6, D17), undo by batch. Export transactions as **CSV, XLSX and JSON**. Exchange rates can be imported from a CSV file, for example a downloaded RBI or ECB reference-rate file. The file is loaded by hand; nothing is fetched. |
| Currency | **INR is the default base currency**, formatted in Indian style (₹1,23,456.78). Other currencies (USD, EUR, GBP, AED, SGD and so on, from the ISO 4217 list) can be switched on in Settings. |
| Foreign-currency entry | **Per transaction:** pick a currency, enter the amount and the exchange rate. The app shows the converted INR (or account-currency) amount and saves both. Example: $50 at 83.20 = ₹4,160.00. The rate defaults to the latest one saved for that currency and can be edited. |
| Foreign-currency accounts | An account can hold another currency, such as a USD wallet. Transfers between currencies ask for the rate or for both amounts. |
| Exchange rates | Rates are entered by hand in Settings → Currencies, with a date history. Reports and net worth convert to INR with the rate in effect on each date. No online rate lookup, because the app is local-only. |
| Backup and restore | Manual export to a location the user picks (Storage Access Framework). Optional encryption with a backup password set once (D5). Optional automatic daily backups in app-private storage, keeping 7, and a reminder to export, because uninstalling the app deletes app-private storage (D8). Safety backup before every restore and migration. |
| Settings | General, appearance, currency, security (set, change or remove the admin password, auto-lock), data (backup, restore, wipe), about |

**Out of scope for v1.0:**
- syncing or merging two devices (a restore replaces the data)
- bank connections (fintrack's GoCardless and SimpleFIN would break local-only)
- shared workspaces, extra roles and invitations
- REST API, email or webhook notifications
- online exchange rates
- importing Actual Budget, YNAB or Firefly III files
- receipt photos, investment price feeds
- macOS and iOS (D31)
- a keyboard-first register and command palette (D9)
- languages other than English

## 5. Portable backup format (`.cunevabak`)

A ZIP file with two entries, stored as it is or encrypted (below):

```
manifest.json   { "format": "cuneva-backup", "format_version": 1,
                  "app_version": "0.1.0", "schema_version": 1, "db_id": "…",
                  "created_at": "…", "platform": "android",
                  "sha256": "<hash of data.sqlite>" }
data.sqlite     a consistent snapshot made with VACUUM INTO (rollback-journal mode, no -wal file)
```

Why it is portable: the SQLite file format is the same on every CPU architecture, and every build
bundles the same SQLite version. Paths, line endings and locale never enter the file. (The test
suite also restores a golden backup made in the Linux test container.) `platform` only records where
the file was made; a restore never refuses a file for it.

**Export:** `VACUUM INTO` a temporary file, then `PRAGMA integrity_check` on the copy, the hash, the
manifest and the ZIP; then the encryption, when it is on. The file goes through the Storage Access
Framework save dialog (a `content://` URI) on Android, and the system save dialog on a computer.

**Encryption (D5, Phase 4):** the user sets a backup password once (separate from the admin
password). Argon2id (64 MiB, 3 passes, 1 lane, random salt) turns it into an X25519 key pair;
only the public key, the salt and the cost are kept on the device (`backups/state.json`), never
the password or the secret key. So the app can encrypt every backup, automatic ones included,
without asking, but cannot open any of them. An encrypted file is:

```
"CUNEVA-ENCRYPTED\n"                 magic
memory KiB, passes, lanes            Argon2id cost (u32 little-endian each)
salt (16) · recipient public key (32) · ephemeral public key (32) · nonce prefix (15)
chunks                               the ZIP, XChaCha20-Poly1305 in 64 KiB chunks
```

The key for each file comes from X25519 with a new ephemeral key and HKDF-SHA256. The chunks use
the STREAM construction (nonce = prefix, chunk counter, last-chunk flag) and authenticate the
header, so a changed, reordered or cut file is refused. The recipient public key in the header
tells a wrong password apart from a damaged file. A switch turns encryption off and on again
without a new password; a new password only affects backups made afterwards. Unencrypted files
restore as before.

**Restore:**

1. Warn that everything is replaced and nothing is merged; the user ticks that they understand. Read
   the file into a staging folder.
   If it is encrypted, ask for the backup password and decrypt it there.
2. Validate: format name, `format_version`, SHA-256, `integrity_check`, the required tables, and
   `schema_version` ≤ the app's schema. A newer backup is refused with "Update the app first".
3. Make a safety backup of the current data, if there is any.
4. Close the connection, replace the file atomically (rename), reopen and run any pending
   migrations. If anything fails, put the safety backup back.
5. **Password:**
   - **Fresh install (no `access.json`):** the setup wizard requires a new admin password before
     the restored data opens. This is the "reset admin password on installation with an old
     restore file" flow.
   - **Existing install:** the current admin password is required to restore, and it stays
     unchanged. Without an admin password (D26) the restore is confirmed in its dialog only.

## 6. Security and privacy notes

- The admin password is an **app lock, not encryption**. Anyone who has the raw `.db` file or an
  unencrypted `.cunevabak` file can read the data. This is the trade-off that lets a restore reset
  the password.
- **Backup encryption** uses its own password (D5), so a forgotten admin password can still be
  reset by restoring. A forgotten backup password cannot be recovered: backups made with it stay
  closed. The UI says so when the password is set, and asks for a tick before unencrypted backups.
- Argon2id runs with parameters tuned to finish in about 0.5 s on a mid-range Android phone
  (64 MiB, 3 passes, 1 lane). The parameters are stored with the hash, so they can change later;
  the hash is rebuilt with the current parameters at the next successful unlock. The verifier never
  leaves the device.
- `access.json` is always written to a temporary file and renamed into place, so an interrupted
  password change leaves either the old or the new password working.
- The admin password is optional (D26). Without one, `access.json` holds no verifier, the app
  never locks, and anyone holding the phone can open it; setup and Settings say so before the
  password is skipped or removed. Removing it needs the current password, which counts toward
  the retry wait.
- Deleting `access.json` brings back the setup wizard with the existing data. This is the same
  trade-off as above: the lock protects the app, not the file.
- Sensitive IPC commands return `Locked` until the app is unlocked. The frontend clears its stores
  when the app locks.
- Tauri capabilities follow least privilege: the dialog, fs (app data plus files the user picks),
  os and log plugins. No shell, no HTTP, and no clipboard or notifications unless a feature needs them.

## 7. Platforms and build

**Docker only.** No toolchain is installed on the host: no Bun, Node, Rust, JDK, Android SDK or
Visual Studio. Every check and build runs through `scripts/docker.ps1`.

| Target | Docker service | Artifacts |
|---|---|---|
| Android arm64 | `android` (starter image) | `Cuneva_<v>_arm64-v8a.apk` and `.aab` (signed when a keystore is supplied) |
| Android x86_64 debug | `android` and `android-emulator` | Emulator APK for testing, including restores between devices |
| Windows x86_64 | `windows-cross` (cargo-xwin); a Windows runner in CI | `Cuneva_<v>_x64_unsigned-setup.exe` (no certificate) |
| Linux x86_64 | `dev`; Ubuntu 22.04 in CI | `Cuneva_<v>_amd64_unsigned.AppImage` and `.deb`, `Cuneva_<v>_x86_64_unsigned.rpm` |
| Checks and tests | `dev` (Linux toolchain image) | Lint, typecheck, Vitest, the web build and the Rust checks and tests run here. |

- The Rust core (database, money, access, backup) has almost no platform-specific code, so `cargo test`
  in the Linux container exercises the same logic that runs on Android. CI also runs it on Windows,
  which does not let an open file be replaced.
- GitHub Actions jobs (checks and Android) are optional later. They need a GitHub repo and your
  OK to push.

## 8. Definition of done (v1.0)

- Every check in AGENTS.md passes: lint, typecheck, Vitest, build, `cargo fmt`, `cargo clippy -D warnings`, `cargo test`.
- Round-trip tests pass:
  - A backup made on a phone restores on the emulator, and the reverse.
  - The golden backup made in the Linux test container restores on Android.
  - Balances, transaction counts and budget totals are identical after each restore.
- Fresh-install restore with a new admin password works on Android, and the old password is
  rejected.
- No outbound network requests while running. Checked with CSP, a capability review and a
  network log.
- `docs/` (architecture, tech stack, development guide) is refreshed. README and CHANGELOG
  are updated.

## 9. Open decisions for the owner

| # | Decision | Proposed default |
|---|---|---|
| D1 | Product name and app identifier | **Decided: Cuneva** (from "cuneiform", the earliest record-keeping), `dev.vanam.cuneva`. Name check in §10. Registry and Play Store checks are due before the first public release (Phase 9). |
| D2 | Base currency | **Decided:** INR by default; other currencies with manually entered exchange rates, per transaction and per account |
| D3 | Budget model | Envelope budget (Actual) with per-category rollover, plus an optional overall monthly budget (D27) |
| D4 | Users | One admin; no extra user profiles in v1.0 |
| D5 | Backup encryption | **Decided 2026-12-16 (brought into Phase 4):** optional. A backup password, separate from the admin password, is set once; a switch then makes every backup encrypted or not. Argon2id → X25519 key pair (only the public key is stored), XChaCha20-Poly1305 (§5). Unencrypted backups need a one-time acknowledgement |
| D6 | Toolchain | **Decided:** Docker only, no host installs. (The Windows cross-compile part is superseded by D10.) |
| D7 | Repository | `git init` in `D:\GitHub Projects\expense-tracker`, starter history not kept (fresh first commit) |
| D8 | Automatic backups | **Decided 2026-12-16:** daily, in app-private storage, keep 7, with a reminder to export a copy, because uninstalling the app deletes app-private storage. **Changed in Phase 4:** a switch, off by default, available once encrypted or unencrypted backups are chosen. Made after unlocking when the newest is 24 h old; safety backups keep the newest 3; the reminder appears when there is data and no export in 30 days |
| D9 | Keyboard-first register and command palette | **Decided 2026-12-16:** not in v1.0. The wide layout stays for tablets; quick-add is the fast-entry path. |
| D10 | Platforms | **Decided 2026-12-16, superseded by D31:** Android only. Windows and Linux are dropped; their build setup was removed in Phase 8. |
| D11 | App lock details (Phase 3) | **Decided 2026-12-16:** Argon2id 64 MiB / t=3 / p=1; auto-lock settings stored device-local in `access.json`; UI preferences (theme, language) stay readable while locked, all financial data is gated; auto-lock after 5 min idle; background lock on with a 30 s grace period. |
| D12 | XLSX export | **Decided 2026-12-17 (Phase 5):** a small XLSX writer on the `zip` crate already used for backups; `calamine` only as a dev-dependency to read the files back in tests. |
| D13 | CSV reading | **Decided 2026-12-17 (Phase 5):** the `csv` crate. |
| D14 | Virtual list | **Decided 2026-12-17 (Phase 5):** `@tanstack/vue-virtual`. |
| D15 | Import duplicates | **Decided 2026-12-17 (Phase 5):** sure duplicate = same bank reference (`import_ref`), never imported again; possible duplicate = same account and amount within ±3 days, shown and left out unless chosen. |
| D16 | Speed targets | **Decided 2026-12-17 (Phase 5):** with 10,000 transactions, first rows under 500 ms, search under 300 ms, scrolling at 50 fps or better. Built for about half of each; checked on the emulator in Phase 5 and on a real phone in Phase 8. |
| D17 | Rules on import | **Decided 2026-12-17:** rules run on import from Phase 6, when the rules engine arrives. |
| D18 | European statements | **Decided 2026-12-17:** CAMT.053 (ISO 20022 XML) and MT940 (SWIFT) import are in Phase 5, with the international number, date, encoding and currency handling. |
| D19 | Rule order | **Decided 2026-12-19 (Phase 6):** rules run in steps. Payee rules first; then category and tag rules, matched against the cleaned payee; then the payee's usual category fills a category still empty. Within a step the first rule that sets a field wins; tags add up. On manual entry, import and auto-post, rules only fill empty fields. Applying a rule to past transactions fills empty fields by default, skips reconciled rows, transfers and splits, and makes a safety backup first. |
| D20 | Alert privacy | **Decided 2026-12-19 (Phase 6):** alerts are private on the lock screen and say only how many items are due, with no names or amounts. A "Show details" switch adds them after a warning. Local only: no push, no network. |
| D21 | Weekend dates | **Decided 2026-12-19 (Phase 6):** per schedule, a date on a Saturday or Sunday stays, moves to the Friday before or moves to the Monday after. The series keeps its own dates; only the due date moves. |
| D22 | Budget rollover | **Decided 2026-12-19 (Phase 7):** each expense category has a rollover switch, on by default, that applies from its month on. On: what is left, or overspent, stays with the category next month. Off: a leftover goes back to "To budget" and an overspend is taken from next month's "To budget". Budgets are in the base currency (INR). Income categories and the starting balances of budget accounts are money to budget. |
| D23 | Missing exchange rate | **Decided 2026-12-19 (Phase 7):** an amount in another currency is converted with the latest rate saved on or before its date. With no such rate it is left out of converted totals (budget, reports, net worth, dashboard) and counted: the screen says "N amounts have no exchange rate" and links to adding one. Nothing is guessed and nothing is fetched online. |
| D24 | Number grouping | **Decided 2026-12-19 (Phase 7):** rupee amounts always use Indian grouping (₹1,23,456.78), whatever the language; other currencies use the language's international grouping. |
| D25 | Transfers between currencies | **Decided 2026-12-19 (Phase 7):** migration 0003 rebuilds the `ledger_violations` view so SQLite checks both sides: the receiving side keeps the amount sent, its currency and the rate, and they must match the sending side exactly. Schema 3; backups of schema 1 and 2 still restore (golden fixtures v1, v2 and v3). |
| D26 | Optional admin password | **Decided 2026-12-20 (after 1.3.0):** the admin password can be skipped at setup (fresh or restore) after a warning, set later in Settings → Security, and removed there with the current password. `access.json` then has `"verifier": null`; the app never locks and auto-lock settings are kept for a later password. Older versions treat such a file as damaged and run setup again (the data stays). |
| D27 | Monthly budget and unbudgeted categories | **Decided 2026-12-20:** an optional overall monthly budget, off by default: one amount in the base currency that applies from the month it is set until changed (0 turns it off). Each month has its amount plus what was left the month before; an overspend is not carried, so the next month starts from its amount again. "Spent" is the expense-category activity of budget accounts, as on the Budget page. It is shown on the Budget page, the dashboard and the Visualizations page, and is separate from the envelope maths. Schema 4 (`monthly_budget`). Also: an expense category with nothing assigned and nothing carried in that month is unbudgeted. It is never counted or alerted as overspent, and what it spent is taken from next month's "To budget" whatever its rollover setting. |
| D28 | Custom dashboards | **Decided 2026-12-23:** dashboards are saved as one value in the `settings` table (`cuneva:dashboards`), so backups carry them and no schema change is needed. Like other preferences they can be read while the app is locked, though no screen shows them then; they hold names the user typed and account IDs, never account names or amounts. At most 10 dashboards of 30 items. A chart of a deleted account says so and never falls back to all accounts. Items a version does not know are left out. |
| D29 | Website | **Decided 2026-12-24:** a public website with the user guide, built with Astro Starlight in `website/` and hosted on GitHub Pages. It counts visits with Umami. The app stays local-only, with no analytics. `doc/` is merged into `docs/`, without the technical and release logs. |
| D30 | Emergency fund and cleared by default | **Decided 2026-12-25:** a new account type, `emergency_fund` ("Emergency fund / runway"), holds money that is never part of "To budget". It is always off budget (checked in Rust and by SQLite) and counts as an asset in net worth. Migration 0005 rebuilds `accounts`; schema 5, and older backups still restore. The app does not work out how many months the fund lasts. Also: every new transaction starts as cleared, including those posted from a schedule. |
| D31 | Windows and Linux apps | **Decided 2027-01-02:** Cuneva also ships for Windows (installer, per user) and Linux (AppImage, deb, rpm), x86_64, with the same features and the same backup files as Android. This supersedes D10. Devices do not sync: a restore replaces everything, and the app warns and asks for a tick first. Only one copy of the app runs at a time. Reminders stay Android-only, because they need a scheduler that works while the app is closed; a computer shows the overdue banner. The packages are not code-signed, for want of a certificate. |


## 10. Name check: "Cuneva" (checked 2026-12-15, web search only; not legal advice)

The MIT license covers copyright in the code and says nothing about the name. Whether a name is
safe to use is a trademark question.

| Name | Finding | Result |
|---|---|---|
| **Cuneva** | Only a surname and a stream in Venezuela ([Mapcarta](https://mapcarta.com/19635104)). The nearest mark is CUNOVA, a German metals company ([Trademark Elite](https://www.trademarkelite.com/trademark/trademark-detail/79375272/CUNOVA)). No apps, software or finance brands found. | **Chosen** |
| Moneta | Several budget apps with that name on the App Store and Google Play; US filings MONETA and MONETACLOUD for expense-management SaaS; many finance brands | Rejected: crowded |
| Koshara | Indian trademark application No. 8102860 (filed 2026-11-03, class 35: accounting and bookkeeping) ([registerkaro](https://www.registerkaro.in/trademark-search/koshara-8102860)) | Rejected: clash in India |
| Pecunio | "Pecunio – Expense Tracker" on the [App Store](https://apps.apple.com/app/id6745524688) | Rejected: same kind of product |
| Arthiva | "Arthiva Money", an Indian personal-finance app on [GitHub](https://github.com/RashikaPadmanaban/Arthiva); [arthiva.ai](https://arthiva.ai/) | Rejected: same field and market |
| Lekhora | A documentation-hosting software product ([DEV](https://dev.to/lekhora/what-gitbook-mintlify-and-readme-actually-cost-a-5-person-team-in-2026-3ahl)) | Runner-up; software overlap |

**Phase 9 check (2026-12-20, by searching the registers and stores directly; not legal advice):**

| Where | Result |
|---|---|
| [USPTO](https://tmsearch.uspto.gov/) wordmark search | **No marks** for CUNEVA, live or dead. The nearest is CUNOVA (cunova GmbH, serial 79375272, live, registered); its classes include **9 and 42** besides metals. A second live CU CUNOVA (79384213) has the same owner and classes. A dead CUNOVA software mark (75070342) was cancelled. |
| Google Play (India) | **No app** named Cuneva. The search shows Canva, Kasava and unrelated apps. |
| cuneva.com | Registered since 2013 (Dynadot); its name servers point to the BrandBucket marketplace, so it is probably for sale. |
| cuneva.app | Registered on 2026-12-09 through IONOS; the owner is not public. |
| cuneva.in | Not registered (the .in registry returns 404). |
| [IP India](https://tmsearch.ipindia.gov.in/) (classes 9, 36, 42) | **Not checked.** The old e-register returned HTTP 503, and the new search portal needs a signed-in account. **The owner should run this search before publishing to a store.** |

The CUNOVA marks differ by one letter and cover software classes in the US. The goods are metals,
not finance apps, but a lawyer should judge the risk before any trademark filing.

A store listing should read "Cuneva — Expense Tracker", so people can tell what the app does from
the name.

## 11. README: "About the name" (written in Phase 0)

The project README gets this section under the title, and the About screen in Settings shows a
one-line version of it.

> ### About the name
>
> **Cuneva** (pronounced *kyoo-NEE-vuh*) is a made-up name that comes from **cuneiform**, the
> wedge-shaped script of ancient Mesopotamia. The word comes from the Latin *cuneus*, "wedge",
> after the marks a reed stylus pressed into wet clay.
>
> Some of the oldest cuneiform tablets, from the city of Uruk in about 3300–3000 BCE, are
> bookkeeping records. They count grain, livestock, rations and debts. Writing itself grew in
> part out of keeping track of who owed what.
>
> Cuneva keeps that idea, a careful record of where your money goes, and keeps it the way clay
> tablets did: locally, in your own hands. Your records stay on your device, in a file you own,
> and you can carry it to another device.
