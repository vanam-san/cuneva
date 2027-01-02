<p align="center">
  <img src="src-tauri/app-icon.svg" width="96" alt="">
</p>

<h1 align="center">Cuneva</h1>

<p align="center">
  A private expense tracker and budget for Android, Windows and Linux.<br>
  Your records stay on your device, in one file you own.
</p>

<p align="center">
  <a href="https://github.com/vanam-san/cuneva/releases/latest"><img src="https://img.shields.io/github/v/release/vanam-san/cuneva" alt="Latest release"></a>
  <a href="https://github.com/vanam-san/cuneva/actions/workflows/ci.yml"><img src="https://github.com/vanam-san/cuneva/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/vanam-san/cuneva" alt="MIT license"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="https://vanam-san.github.io/cuneva/">User guide</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <img src="docs/screenshots/desktop-dashboard.png" width="97%" alt="Cuneva on a computer: the menu, key figures and charts side by side">
</p>
<p align="center">
  <img src="docs/screenshots/phone-dashboard.png" width="19%" alt="Dashboard: money to budget, net worth, income and spending this month, and spending so far against last month">
  <img src="docs/screenshots/phone-visualizations.png" width="19%" alt="Where the money went: income flowing into spending groups and what was left over">
  <img src="docs/screenshots/phone-budget.png" width="19%" alt="Budget for a month: money to budget, income, assigned and available">
  <img src="docs/screenshots/phone-transactions.png" width="19%" alt="Transactions grouped by day, with search, filters and an add button">
  <img src="docs/screenshots/phone-dashboard-edit.png" width="19%" alt="Editing a dashboard: buttons to move, change and remove each chart">
</p>
<p align="center">
  <img src="docs/screenshots/tablet-visualizations.png" width="48%" alt="Charts in two columns on a tablet">
  <img src="docs/screenshots/tablet-budget-dark.png" width="48%" alt="Budget on a tablet in dark mode, with assigned, spent and available money for each category">
</p>
<p align="center"><sub>Cuneva on Linux and on an Android emulator, with made-up data.</sub></p>

## Why Cuneva

- **Private by design.** No account, no server, no ads, no tracking. The app itself
  makes no network connections, and on Android it does not even have permission to. On Windows, a
  Microsoft component can send Microsoft its own diagnostic data. See [Privacy](PRIVACY.md).
- **Yours to keep.** Everything is in one file. A backup made on your phone restores on your
  computer and the other way round, and you can export your records to CSV, Excel or JSON at any time.
- **Free and open source,** under the MIT license.

## Features

The main ones. The website lists [every feature](https://vanam-san.github.io/cuneva/guide/features/).

**Track**

- Cash, bank accounts, cards, loans, investments and an emergency fund, with transfers, split
  transactions, payees and tags.
- Bills and income that repeat: post, skip or add them by themselves, with a private reminder before
  a bill is due (Android).
- Rules that fill in the category or payee for you.
- Bank statement import: CSV, OFX/QFX, QIF, CAMT.053 and MT940, with a preview and undo.
- Rupees by default, and other currencies with exchange rates you enter.

**Plan**

- A budget for each category, with what is left carried to the next month.
- An optional monthly budget for all your spending.

**Understand**

- Dashboards you put together yourself, from key figures and 15 charts.
- See where your money went, day by day, by category, payee, tag or account, and how your net
  worth is moving.
- Save any chart as an image or its figures as CSV.

**Protect**

- An optional admin password, with automatic locking.
- Backups you can encrypt with a separate password, made automatically every day if you like.
- One backup file for Android, Windows and Linux.

> [!IMPORTANT]
> Your records exist only on your device. Export a backup file and keep it somewhere else: if the
> phone is lost or Cuneva is uninstalled, the backup is the only way to get them back.
> The admin password locks the app but does not encrypt your data.

## Install

### Android

You need a phone or tablet with **Android 7.0 or newer** and a 64-bit ARM processor (nearly all
current devices).

1. On your device, open the [latest release](https://github.com/vanam-san/cuneva/releases/latest)
   and download the file ending in `_arm64-v8a.apk`.
2. Open it. Android asks once whether your browser may install apps; allow it.
3. Open Cuneva and choose **Start fresh**, or **Restore from a backup**.

### Windows and Linux

From version 1.10.0, for 64-bit Intel or AMD computers. From the
[latest release](https://github.com/vanam-san/cuneva/releases/latest), download:

| Your computer | File ending in |
|---|---|
| Windows 10 or 11 | `_x64_unsigned-setup.exe` |
| Debian, Ubuntu, Mint | `_amd64_unsigned.deb` |
| Fedora, openSUSE | `_x86_64_unsigned.rpm` |
| Other Linux | `_amd64_unsigned.AppImage` (make it executable, then run it) |

The files are not code-signed, so Windows may show "Windows protected your PC": check the download,
then choose **More info › Run anyway**.

To bring your records over, export a backup on one device and restore it on the other. **A restore
replaces everything in Cuneva there; it does not merge.**

### Updates and checks

To update, install the newer version over the old one; your records stay. To check a download, compare
it with `SHA256SUMS.txt` on the release page. The [user guide](https://vanam-san.github.io/cuneva/) explains the
first start, backups and what to do if you forget a password.

## Build it yourself

Everything runs in Docker with Linux containers, so nothing else needs installing. On Windows, in
PowerShell:

```powershell
./scripts/docker.ps1 -Build                  # build the toolchain image (once)
./scripts/docker.ps1 bun install
./scripts/docker.ps1 -Ports bun run dev      # browser preview at http://localhost:1420
```

On Linux, or where `docker` runs inside WSL, use Compose directly:

```bash
docker compose build dev
docker compose run --rm dev bun install
docker compose run --rm --service-ports dev bun run dev
```

The browser preview keeps its own sample storage and is meant for working on the screens. To build
the Android app:

```powershell
./scripts/docker.ps1 -Android -Build                 # build the Android toolchain image (once)
./scripts/docker.ps1 -Android bun run build:android  # APK and AAB in dist-artifacts/
```

And the desktop packages:

```powershell
./scripts/docker.ps1 bun run build:desktop linux             # AppImage, deb and rpm
./scripts/docker.ps1 -Windows -Build                         # build the Windows image (once)
./scripts/docker.ps1 -Windows bun run build:desktop windows  # setup.exe
```

Cuneva is built with [Tauri 2](https://v2.tauri.app/), Rust, SQLite, Vue 3, TypeScript, Tailwind CSS
and shadcn-vue, with [Bun](https://bun.sh/) as the only JavaScript runtime. The
[development guide](docs/development.md) covers every command, the emulator, signing and releases.

## Help and contributing

- **A question or a problem?** Start with [Getting help](SUPPORT.md).
- **Want to help?** Bug reports, ideas, documentation and code are all welcome:
  [Contributing](CONTRIBUTING.md). Everyone taking part follows the
  [Code of Conduct](CODE_OF_CONDUCT.md).
- **Found a security problem?** Please report it privately: [Security policy](SECURITY.md).

| Document | What is in it |
|---|---|
| [Website and user guide](https://vanam-san.github.io/cuneva/) | Using the app, backups, restoring, common questions |
| [Privacy](PRIVACY.md) | What is stored, where, and which permissions are used |
| [Changelog](CHANGELOG.md) | What changed in each version |
| [Project sheet](PROJECT_SHEET.md) | Scope, data model and decisions |
| [Architecture](docs/architecture.md) and [technology stack](docs/tech-stack.md) | How it is built |
| [Development guide](docs/development.md) | Commands, Android, Windows, Linux, versioning and releases |
| [Development phases](DEVELOPMENT_PHASES.md) | Project history |

## About the name

**Cuneva** (*kyoo-NEE-vuh*) comes from **cuneiform**, the wedge-shaped script of ancient
Mesopotamia; the Latin *cuneus* means "wedge". Some of the oldest tablets, from Uruk in about
3300–3000 BCE, are bookkeeping records that count grain, livestock, rations and debts. Writing
itself grew in part out of keeping track of who owed what.

Cuneva keeps that idea, a careful record of where your money goes, and keeps it the way clay
tablets did: locally, in your own hands.

## License

[MIT](LICENSE). Cuneva started from
[tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter).
