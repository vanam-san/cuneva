# Cuneva

A private, local-only expense tracker and budget for **Android** phones and tablets. Your data
stays on your device, in one file you own, and you can carry it to another device: a backup made
on one phone restores on another, or on a fresh install.

Built with **Tauri 2, Rust, Vue 3, TypeScript, Tailwind CSS 4 and shadcn-vue**, with **Bun** as
the only JavaScript runtime. It started from
[tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter).

> **Status:** version 1.3.0. The first release was 1.2.0 (numbered after the starter project's 1.1.0). See the [user guide](docs/user-guide.md) for
> backups, restoring and forgotten passwords, [CHANGELOG.md](CHANGELOG.md) for what is in each
> release and [PROJECT_SHEET.md](PROJECT_SHEET.md) for the full scope.

## About the name

**Cuneva** (pronounced *kyoo-NEE-vuh*) is a made-up name that comes from **cuneiform**, the
wedge-shaped script of ancient Mesopotamia. The word comes from the Latin *cuneus*, "wedge",
after the marks a reed stylus pressed into wet clay.

Some of the oldest cuneiform tablets, from the city of Uruk in about 3300–3000 BCE, are
bookkeeping records. They count grain, livestock, rations and debts. Writing itself grew in part
out of keeping track of who owed what.

Cuneva keeps that idea, a careful record of where your money goes, and keeps it the way clay
tablets did: locally, in your own hands.

## Features

- **Local only.** No server, no account, no telemetry, no network calls.
- **Accounts and transactions:** transfers, splits, payees, tags, day/week/month views and
  quick-add.
- **Envelope budget** with rollover, an optional **monthly budget** that carries what is left,
  **rules** that auto-categorize, and **recurring** bills and income.
- **Reports and dashboard:** spending by category, income vs. expense, cash flow, net worth, with
  PNG, CSV and Excel export.
- **Visualizations:** where the money went (income flowing into spending), a daily spending
  calendar, this month against last month, and spending by group, payee, tag and weekday.
- **Alerts** before a bill is due and when one is overdue, private by default, and set again after
  the phone restarts.
- **INR by default**, plus other currencies with exchange rates you enter.
- **Import** CSV (with a fill-in template), OFX/QFX, QIF, CAMT.053 and MT940; **export** CSV,
  XLSX and JSON.
- Optional **admin password** app lock, with auto-lock when idle and when the app goes to the
  background. It can be skipped at setup, set later, or removed in Settings → Security.
- **Portable backups** (`.cunevabak`) that restore on any Android device. Restoring an old backup
  on a fresh install lets you set a **new** admin password.

> The admin password locks the app; it does not encrypt your data. Backups can be encrypted with
> a separate backup password; keep that password somewhere safe, because it cannot be recovered.

## Screenshots

Cuneva 1.3.0 on an Android 17 emulator, with sample data.

<p>
  <img src="docs/screenshots/phone-dashboard.png" width="200" alt="Dashboard on a phone: To budget, net worth, income and spending this month, and budget progress">
  <img src="docs/screenshots/phone-budget.png" width="200" alt="Budget on a phone: the month's income, assigned and available money">
  <img src="docs/screenshots/phone-reports.png" width="200" alt="Reports on a phone: spending by category for the last six months as a donut chart">
  <img src="docs/screenshots/tablet-budget-dark.png" width="278" alt="Budget on a tablet in dark mode: categories with assigned, spent and available amounts">
</p>

## Development

No host toolchain is needed: everything runs in Docker (Docker Desktop with the Linux engine).

```powershell
./scripts/docker.ps1 -Build                  # build the toolchain image
./scripts/docker.ps1 bun install
./scripts/docker.ps1 -Ports bun run dev      # browser preview at http://localhost:1420
```

Checks:

```powershell
./scripts/docker.ps1 bun run lint
./scripts/docker.ps1 bun run typecheck
./scripts/docker.ps1 bun run test
./scripts/docker.ps1 bun run build
./scripts/docker.ps1 cargo fmt --manifest-path src-tauri/Cargo.toml --check
./scripts/docker.ps1 cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
./scripts/docker.ps1 cargo test --manifest-path src-tauri/Cargo.toml
```

Android packages:

```powershell
./scripts/docker.ps1 -Android -Build                 # build the Android toolchain image
./scripts/docker.ps1 -Android bun run build:android  # release APK + AAB in dist-artifacts/
```

See the [development guide](doc/development.md) for Android builds, the emulator, signing,
versioning and releases.

## Documentation

- [User guide](docs/user-guide.md): backups, restore and forgotten passwords
- [PROJECT_SHEET.md](PROJECT_SHEET.md) (scope) and [DEVELOPMENT_PHASES.md](DEVELOPMENT_PHASES.md) (plan)
- [Architecture](doc/architecture.md), [technology stack](doc/tech-stack.md),
  [technical log](doc/technical-log.md) and [releases](doc/releases.md)
- [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md)

## License

[MIT](LICENSE).
