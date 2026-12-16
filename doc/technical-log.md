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

## Uncommitted — Phase 0: rename to Cuneva, version 0.1.0, Windows cross-compile toolchain

Working-tree snapshot; its commit ID is assigned when it is committed. Reconcile this entry from
Git on the next refresh.

- **Scope:** 66 paths:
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
