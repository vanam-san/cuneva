# Architecture

Cuneva is one app for Android, Windows and Linux, in two halves. A Vue 3 interface runs in the system
WebView, and a Rust core, built with Tauri 2, owns the data. They talk only through typed commands, and nothing goes
over a network. Refresh this page when a component or a relationship changes.

## The parts

```mermaid
flowchart TB
  subgraph UI["Vue 3 interface (src/)"]
    direction LR
    pages["Pages and components"]
    stores["Pinia stores"]
    services["services/"]
    pages --> stores --> services
  end
  subgraph Core["Rust core (src-tauri/src/)"]
    direction LR
    commands["commands/"]
    vault{{"Vault: app lock"}}
    logic["services/, import/,<br/>export/, backup/"]
    database["database/"]
    commands --> vault --> logic --> database
  end
  subgraph Device["Private storage"]
    direction LR
    db[("cuneva.db")]
    access[("access.json")]
    backups[("backups/")]
  end
  services -- "invoke" --> commands
  database --> db
  vault --> access
  logic --> backups
```

| Part | Where | What it does |
|---|---|---|
| Pages and layouts | `src/pages`, `src/layouts` | One set of pages. `MobileLayout` is for Android and narrow windows, `DesktopLayout` for computers, `BareLayout` setup and unlock |
| Navigation | `src/config/navigation.ts` | The one list that routes, menus, bottom bar and breadcrumbs come from |
| Stores | `src/stores` | Lock state, ledger cache, settings, appearance, dashboards |
| Services | `src/services` | Typed command wrappers, native APIs, storage, error handling |
| Commands | `src-tauri/src/commands` | The only entry points to Rust |
| Lock | `src-tauri/src/access` | Password check, retry wait, auto-lock |
| Logic | `src-tauri/src/services` | Budget, rules, recurrence, alerts, exchange rates. Tested without the interface |
| Database | `src-tauri/src/database` | Connection, migrations and queries |
| Files | `src-tauri/src/{import,export,backup}` | Statements, exports, `.cunevabak` files |

In a plain browser, `ledgerBackend()` uses a labelled preview ledger in localStorage instead of
Rust. Import, export and backup need the app.

## The app lock

Rust decides whether the app is locked; the interface only mirrors it.

```mermaid
flowchart TB
  start(["App starts"]) --> setup{"Set up?"}
  setup -- "no" --> wizard["Setup or restore"]
  setup -- "yes" --> pass{"Has a password?"}
  pass -- "no" --> open["Unlocked"]
  pass -- "yes" --> locked["Locked"]
  wizard --> open
  locked -- "right password" --> open
  open -- "idle, background<br/>or Lock now" --> locked
```

- **Every data command is gated.** `Vault` pairs the database with the lock, and `conn()` returns
  `Locked` until the app is unlocked. Only the key-value settings are readable before that. Tests
  keep data commands off the ungated connections.
- **`access.json` stays on the device,** outside the data file and every backup. It holds an
  Argon2id verifier (64 MiB, 3 passes), or none when the owner chose no password (D26); without one
  the app never locks. Writes are atomic, so an interrupted password change keeps the old password.
- **Wrong passwords wait.** From the fifth, each try waits 30 seconds, doubling to 15 minutes. The
  wait survives a restart.
- **Locking** happens after the idle time, which Rust also checks on its own clock, and after the
  background grace period. `withSystemDialog()` pauses the background lock while a file picker is
  open.
- If the state cannot be read at startup, the app stops rather than opening unlocked.

## Data

- **Migrations** are numbered SQL files tracked by `PRAGMA user_version`. Each runs in its own
  transaction. A file with a newer schema than the app is refused.
- **Accounts** outside the budget count only in net worth. An emergency fund (D30) is always one of
  them: the form, Rust and a `CHECK` in SQLite all refuse it in the budget.
- **Money** is an integer number of minor units, never a float. Rates are exact decimal strings, and
  conversion rounds half to even. `src/lib/money.ts` mirrors `money.rs`.
- **Queries** bind every value; SQL text comes only from fixed strings.
- **SQLite protects the ledger.** Splits and transfers are written as a group. When it closes, a
  trigger refuses split parts that do not add up, a transfer whose sides do not match, or a category
  on a transfer between two budget accounts. Every write path goes through `in_group`.
- **Totals** count a split once. Budgets and reports convert each amount at the rate in effect on
  its date; amounts with no rate are left out and counted (D23).
- **Settings and dashboards** live in the `settings` table, so backups carry them. Appearance stays
  in localStorage, because it is needed before the first paint.

## Backup and restore

A `.cunevabak` file is a ZIP with `manifest.json` and `data.sqlite`, a clean snapshot of the
database.

```mermaid
flowchart TB
  file[".cunevabak"] --> check["Decrypt and check<br/>in a work folder"]
  check --> safety["Safety backup<br/>of current data"]
  safety --> swap["Swap the data file"]
  swap -- "works" --> done["Reload the app"]
  swap -- "fails" --> undo["Put the old file back"]
```

- **Encryption** is optional. The backup password becomes, through Argon2id, an X25519 key pair, and
  only the public key is kept. The app can therefore seal every backup without asking, but cannot
  open one without the password. The format is in
  [PROJECT_SHEET.md](../PROJECT_SHEET.md#5-portable-backup-format-cunevabak).
- **A restore needs the current admin password** when there is one. On a fresh install a new one can
  be chosen, because backups never hold it.
- **Files are reached only through the system picker.** `check_location` refuses any other path.

## Import and export

- Rust reads the statement (up to 20 MiB); the file itself never crosses to the interface.
  `import/text.rs` decodes it, and one module per format turns it into rows.
- The preview shows what was detected, and every choice can be changed. Rows with a known bank
  reference are duplicates; the same amount within 3 days is a possible one.
- An import is one transaction, recorded as a batch so that it can be undone. Values in the file come
  first, and rules fill only what is empty.
- `export/` writes CSV, Excel or JSON to the place the user picked. CSV values that look like
  formulas are made safe.
- On a computer, `write_out` (`commands/backup.rs`) writes every saved file to a temporary file in
  the chosen folder and renames it over the old one when it is complete. Android gives access to one
  document only, so there it is overwritten in place.
- The interface makes charts and report CSV files and hands them to `file_save`, which on a
  computer accepts only a location the user has picked, now or earlier. The interface cannot write
  files itself.

## Screens

- **Transactions** load 200 at a time, by date and ID, and only the visible rows are drawn. A test
  keeps these queries on their indexes.
- **Ledger changes** go through `ledger.changed()`, which reloads the cached lists and tells every
  open view to refresh.
- **Charts:** `config/charts.ts` lists all 15, and `chartViews.ts` turns data into each chart, its
  spoken label and its CSV. Dashboards, Reports and Visualizations share them. Charts load near the
  screen, and ECharts only with the first chart. `EChart.vue` keeps a chart's popup under the app's
  own bars and closes it on a tap elsewhere, on scrolling, or after 4 seconds on a touch screen.
- **Dashboards** (D28): `lib/dashboards.ts` holds the rules and ignores saved items it does not know.
  Items with the same period and account share one request.
- **Errors** are logged on the device and shown as a message. A failed page shows **Try again**, and
  a failure before the app starts shows a plain screen with a Reload button.

## Platforms

- **Status bar (Android):** the app draws behind it. `services/systemBars.ts` tells `MainActivity.kt`
  which theme is shown, so the clock and icons stay readable when it differs from the phone's theme.
- **Reminders** are Android-only (`alertsAvailable()`), because Android delivers them while the app is
  closed. A computer shows the overdue banner.
- **Picked files** are `content://` URIs on Android and paths on a computer. `check_location` refuses a
  path that resolves into the app's own data folder, whatever its spelling or links.
- **One copy at a time:** on a computer a second start shows the open window
  (`tauri-plugin-single-instance`, and on Linux also a lock on `running.lock` in the data folder), so nothing else uses the data file during a restore.

## Security

- **No network.** The content security policy allows only the app itself and its command bridge, and
  Android release builds have no `INTERNET` permission.
- **Least privilege.** Each command needs its own grant in `capabilities/default.json`;
  `mobile.json` adds the back button and local alerts. There is no shell, HTTP or clipboard access,
  and tests enforce this.
- Android's own backup and device transfer are switched off for the app's data.

## Build and release

```mermaid
flowchart TB
  pr["Pull request"] --> ci["ci.yml<br/>checks, debug APK,<br/>desktop packages"]
  pr --> master["master"]
  master -- "VERSION changed" --> tag["release-tag.yml<br/>tags the version"]
  tag --> release["release.yml<br/>signed APK and AAB,<br/>Windows and Linux packages"]
  release --> draft["Draft release"]
  master -- "docs or website changed" --> web["website.yml"]
  web --> pages["GitHub Pages"]
```

- `VERSION` is the single source of the version. The release checks refuse a bump smaller than the
  commits need, and files without the product, version and architecture in their names.
- `android-build.yml` and `desktop-build.yml` build the packages for both CI and releases. The Rust
  tests also run on Windows there.
- `scripts/emulator-check.ts` opens every page of the debug app on an emulator, at phone and tablet
  size in both themes, and fails on serious accessibility problems.
- `website/` is a separate Bun project that shares no code with the app. It copies in the
  repository's documents before each build. Only the website can count visits (Umami); the app has no
  analytics.

The [development guide](development.md) has the commands and the release steps.
