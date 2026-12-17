# Cuneva

A private, local-only expense tracker and budget for **Android** phones and tablets. Your data
stays on your device, in one file you own, and you can carry it to another device: a backup made
on one phone restores on another, or on a fresh install.

Built with **Tauri 2, Rust, Vue 3, TypeScript, Tailwind CSS 4 and shadcn-vue**, with **Bun** as
the only JavaScript runtime. It started from
[tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter).

> **Status:** Phase 4 (backup and restore) complete and awaiting acceptance; Phase 5 (accounts,
> transactions, categories, import) is next. Most features below are planned, not built yet. See
> [DEVELOPMENT_PHASES.md](DEVELOPMENT_PHASES.md) for progress and
> [PROJECT_SHEET.md](PROJECT_SHEET.md) for the full scope.

## About the name

**Cuneva** (pronounced *kyoo-NEE-vuh*) is a made-up name that comes from **cuneiform**, the
wedge-shaped script of ancient Mesopotamia. The word comes from the Latin *cuneus*, "wedge",
after the marks a reed stylus pressed into wet clay.

Some of the oldest cuneiform tablets, from the city of Uruk in about 3300–3000 BCE, are
bookkeeping records. They count grain, livestock, rations and debts. Writing itself grew in part
out of keeping track of who owed what.

Cuneva keeps that idea, a careful record of where your money goes, and keeps it the way clay
tablets did: locally, in your own hands.

## Planned features (v1.0)

- **Local only.** No server, no account, no telemetry, no network calls.
- **Accounts and transactions:** transfers, splits, payees, tags, day/week/month views and
  quick-add.
- **Envelope budget** with rollover, **rules** that auto-categorize, and **recurring** bills and
  income.
- **Reports and dashboard:** spending by category, income vs. expense, cash flow, net worth.
- **INR by default**, plus other currencies with exchange rates you enter.
- **Import** CSV, OFX/QFX and QIF; **export** CSV, XLSX and JSON.
- **Admin password** app lock, with auto-lock when idle and when the app goes to the background.
- **Portable backups** (`.cunevabak`) that restore on any Android device. Restoring an old backup
  on a fresh install lets you set a **new** admin password.

> The admin password locks the app; it does not encrypt your data. Backups can be encrypted with
> a separate backup password; keep that password somewhere safe, because it cannot be recovered.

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

See the [development guide](doc/development.md) for Android builds, the emulator, signing,
versioning and releases.

## Documentation

- [PROJECT_SHEET.md](PROJECT_SHEET.md) (scope) and [DEVELOPMENT_PHASES.md](DEVELOPMENT_PHASES.md) (plan)
- [Architecture](doc/architecture.md), [technology stack](doc/tech-stack.md),
  [technical log](doc/technical-log.md) and [releases](doc/releases.md)
- [CHANGELOG.md](CHANGELOG.md), [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md)

## License

[MIT](LICENSE).
