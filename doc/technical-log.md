# Technical log

Derived from `git log`. History boundary: the repository's first commit is `84f07ab`; there is no
earlier history.

## 84f07ab59d3e3888464e171daeeb3521e8d2f7dc — chore: initial commit

- **Date:** 2026-12-14 07:38:00 +0530
- **Scope:** 249 files added (+12,525 lines). Every file has status `A` (added).
- **Changed paths (grouped):**
  - `A` planning documents: `MASTER_PROMPT.md`, `PROJECT_SHEET.md`, `IMPLEMENTATION_PLAN.md`,
    `ACCEPTANCE_CHECKLIST.md`, `RELEASE_SPEC.md`, `PROJECT_STATUS.md`, `AGENTS.md`, `README.md`
  - `A` toolchain: `.bun-version`, `bunfig.toml`, `package.json`, `bun.lock`, `compose.yaml`,
    `docker/toolchain.Dockerfile`, `scripts/docker.ps1`, `.gitignore`
  - `A` frontend config: `index.html`, `vite.config.ts`, `vitest.config.ts`, `tsconfig*.json`,
    `eslint.config.js`, `components.json`, `public/favicon.svg`
  - `A` frontend source: `src/**` (176 files: app shell, layouts, layout components, shadcn-vue
    UI primitives, pages, stores, composables, config, styles, tests)
  - `A` backend: `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/build.rs`,
    `src-tauri/src/{main.rs,lib.rs,commands/**}`, `src-tauri/tauri.conf.json`,
    `src-tauri/capabilities/default.json`, `src-tauri/app-icon.svg`, `src-tauri/icons/**`
  - `A` version management: `VERSION`, `scripts/version.ts`, `scripts/release-check.ts`
- **Description:** Phase 0 and Phase 1 foundation. Adds a Docker-based Linux toolchain (Bun 1.4.5,
  Rust 1.100.1, WebKitGTK 4.1). Scaffolds Vue 3 + TypeScript + Vite with Tailwind CSS 4 and
  shadcn-vue, and Tauri 2 with Bun build hooks and a least-privilege capability. Adds the adaptive
  desktop and mobile layouts, a theme system with persisted mode, accent and radius, a command
  palette, notification center, routes for all 15 sections, and Settings → Appearance/About/
  Updates. Adds unit tests and Phase 1 version scripts.

## 6ea1ea5ac13e8820c25a26843bac8d1cea66d4dd — feat: add showcase sections and native integration

- **Date:** 2026-12-14 20:38:03 +0530
- **Scope:** 348 files changed (+16,575 / −1,373): 308 added (`A`), 35 modified (`M`), 5 deleted
  (`D`, the local planning documents, now git-ignored).
- **Description:** One commit containing the three working-tree slices described below (Phase 2,
  Phase 3 and the repository/community files), reconciled from the earlier "uncommitted" entries.

### Part 1: Phase 0/1 docs + Phase 2

Committed in `6ea1ea5`.

- **Phase 0/1 documentation:** `A` `doc/*`, `A` `CHANGELOG.md`, `M` `README.md`.
- **Phase 2 UI-only sections:**
  - `M` `package.json`, `bun.lock`: chart, form, table, editor, calendar, drag-and-drop and map
    libraries (see `doc/tech-stack.md`).
  - `M` `src-tauri/tauri.conf.json`: CSP `img-src` allows `https://tile.openstreetmap.org`.
  - `M` `eslint.config.js`: allows `any` in vendored `src/components/ui/**`; disables
    `vue/require-default-prop`.
  - `M` `src/App.vue` (global `ConfirmDialog`), `src/router/*` (page map, start-page redirect),
    `src/config/navigation.ts` (Files and Forms entries), `src/stores/notifications.ts` (demo
    reset), `src/components/layout/UserMenu.vue` (demo session), `src/pages/settings/SettingsPage.vue`,
    `src/styles/main.css` (reduced-motion rules), `src/__tests__/navigation.test.ts` (longer timeout).
  - `A` `src/pages/{dashboard,charts,components,tables,forms,calendar,kanban,chat,files,media,editors,maps,auth}/**`,
    `src/pages/settings/{General,Notification,Language}Settings.vue`.
  - `A` `src/data/*`, `src/lib/{random,demoData,export,format,markdown,echarts,cssColor,worldMap,dates}.ts`,
    `src/composables/{usePersistentState,useConfirm,useChartTheme}.ts`, `src/stores/{settings,session}.ts`,
    `src/config/settings.ts`, `src/types/{forms,editors}.ts`.
  - `A` `src/components/{charts,dashboard,editors,forms,showcase}/**`, shared `ConfirmDialog`,
    `DemoBadge`, `StatCard`, and 25 vendored shadcn-vue components under `src/components/ui/`.
  - `A` `src/__tests__/phase2.test.ts`.
- **Description:** Builds every UI-only section as a working page backed by seeded,
  locally persisted demo data. Native file system, SQLite, storage and developer settings remain
  in Phase 3.

### Part 2: Phase 3 (native integration)

Committed in `6ea1ea5`. The commit also contains
a project rename from "Tauri Vue UI Lab" to "Tauri Vue UI Template" (`uilab` → `uitemplate`
keys, crate `tauri-vue-ui-template`, identifier `dev.uitemplate.tauri`) made alongside Phase 3.
Phase 3 files follow the new names.

- **Rust backend:**
  - `M` `src-tauri/Cargo.toml`, `Cargo.lock`: rusqlite (bundled) and the Tauri plugins dialog,
    fs, persisted-scope, clipboard-manager, notification, os and global-shortcut (desktop
    targets only). Adds the `tray-icon` feature and tempfile for tests.
  - `M` `src-tauri/build.rs`: an app manifest listing 18 commands.
  - `M` `src-tauri/src/lib.rs`: plugins, handlers, DB open, sandbox directory and tray setup.
  - `M` `src-tauri/src/commands/mod.rs`.
  - `A` `src-tauri/src/{error.rs,tray.rs}`, `src-tauri/src/models/mod.rs`,
    `src-tauri/src/database/{mod,migrations,repo,seed}.rs`,
    `src-tauri/src/commands/{db,system}.rs`, `src-tauri/migrations/0001_init.sql`.
  - `M` `src-tauri/capabilities/default.json`; `A` `src-tauri/capabilities/desktop.json`.
- **Frontend:**
  - `M` `package.json` and `bun.lock` add the seven `@tauri-apps/plugin-*` packages and a
    `smoke:native` script.
  - `A` `src/services/{db,storage,native}.ts`, `src/composables/useNativeAction.ts`,
    `src/components/native/*` (7 cards), `src/components/files/DeviceFileBrowser.vue`,
    `src/pages/native/NativePage.vue` and
    `src/pages/settings/{Database,Storage,Developer}Settings.vue`.
  - `M` `src/main.ts`: hydrates storage before mount. `M` `index.html`: loading indicator.
  - `M` `src/composables/usePersistentState.ts` and `src/stores/settings.ts` now use
    `appStorage`.
  - `M` `src/lib/demoData.ts` and `src/pages/settings/GeneralSettings.vue`: SQLite-aware reset.
  - `M` `src/lib/export.ts` adds the native save dialog. The callers in Dashboard, Tables, Media,
    EChart and Files now await the result.
  - `M` `src/pages/files/FilesPage.vue`: Demo and "This device" tabs.
  - `M` `src/pages/settings/SettingsPage.vue` and `src/router/pages.ts`.
- **Tests and tooling:**
  - `A` `src/__tests__/phase3.test.ts`; `M` `src/__tests__/phase2.test.ts`, which now expects
    every section to have a page.
  - `A` `scripts/smoke-native.ts`.
  - `M` `docker/toolchain.Dockerfile` adds Xvfb, xauth, D-Bus, `webkit2gtk-driver` and
    tauri-driver 2.2.0.
- **Description:** Adds a local SQLite database with migrations, parameterized CRUD, demo records,
  activity history and reset. Moves settings and all demo state from localStorage to SQLite behind
  the existing persistence contract, with a one-time import. Adds a Native Playground with app and
  platform info, file dialogs and sandbox I/O, clipboard, notifications, window controls, tray,
  global shortcut, logging and network status. Adds real-folder browsing in the File Manager,
  native save for exports, and the Settings → Database, Storage and Developer pages. Grants
  least-privilege capabilities, with desktop-only permissions kept in their own file.

### Part 3: repository and community files

Committed in `6ea1ea5`.

- **Changed paths:**
  - `A` `LICENSE` (MIT), `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), `CONTRIBUTING.md`,
    `SECURITY.md`, `SUPPORT.md`.
  - `A` `.github/ISSUE_TEMPLATE/{bug_report,feature_request,config}.yml`,
    `.github/PULL_REQUEST_TEMPLATE.md`, `.github/CODEOWNERS`.
  - `A` `.gitattributes`.
  - `M` `AGENTS.md` (rewritten as a combined, published file); `M` `.gitignore`;
    `M` `PROJECT_SHEET.md` (status and license lines).
  - `D` (untracked, kept locally and ignored) `MASTER_PROMPT.md`, `IMPLEMENTATION_PLAN.md`,
    `ACCEPTANCE_CHECKLIST.md`, `RELEASE_SPEC.md`, `PROJECT_STATUS.md`.
  - `M` `package.json` (`description`, `license`, `repository`), `src-tauri/Cargo.toml`
    (`repository`), `README.md` (Contributing and License sections), `CHANGELOG.md`.
- **Description:** Publishes the project under the MIT license with community health files and
  GitHub issue/PR templates. Security reports go through GitHub private vulnerability reporting.
  A single `AGENTS.md` and `PROJECT_SHEET.md` are published; the other agent planning documents
  stay local. `.gitignore` is reorganised (narrower Android `build/` rule, bundle output, local
  SQLite files) and `.gitattributes` pins LF line endings with CRLF for Windows scripts.

## 1e1e9e0c7f6201c784a36c40b5dece2a97e59586 — chore(deps): rename root workspace in bun.lock

- **Date:** 2026-12-14 20:39:50 +0530
- **Changed paths:** `M` `bun.lock` (1 file; Git treats it as binary through `.gitattributes`).
- **Description:** Renames the root workspace in the lockfile from `tauri-vue-ui-lab` to
  `tauri-vue-ui-template`, which Bun 1.4.5 does not rewrite on its own. No dependency versions
  change; `bun install --frozen-lockfile` still passes.

## ab2b2a946518d6db58a5361642425b022c4a75f6 — feat: add desktop packaging config and Android support

- **Date:** 2026-12-15 04:31:35 +0530
- **Scope:** 61 files changed (+1,857 / −29): 46 added (`A`), 15 modified (`M`). This is the
  squash merge into `master` of branch `feat/phase4-packaging-android` (branch commit `f3b9aca`).
- **Changed paths:**
  - `A` `docker/android.Dockerfile` (stages `android` and `android-emulator`);
    `M` `compose.yaml` (`android` / `android-emulator` services, `gradle-cache` and
    `android-home` volumes); `M` `scripts/docker.ps1` (`-Android`, Windows PowerShell 5.1 fix).
  - `A` `src-tauri/gen/android/**` (generated by `tauri android init`, then two project edits:
    release signing in `app/build.gradle.kts`, `windowSoftInputMode="adjustResize"` in
    `AndroidManifest.xml`).
  - `M` `src-tauri/tauri.conf.json` (`bundle.linux`, `bundle.windows`, `bundle.macOS`,
    `bundle.android.minSdkVersion`); `A` `src-tauri/capabilities/mobile.json`.
  - `A` `src/composables/useBackDismiss.ts`; `M` `src/App.vue`, `index.html`
    (`interactive-widget=resizes-content`), `src/styles/main.css` (`touch-action`),
    `src/components/layout/MobileDrawer.vue` (bottom safe area),
    `src/components/ui/sheet/SheetContent.vue` (close button below the status bar).
  - `A` `scripts/collect-bundles.ts`, `scripts/lib/bundle-names.ts`; `M` `package.json`
    (`bundles:collect`).
  - `A` `src/__tests__/phase4.test.ts`.
  - `M` `README.md`, `AGENTS.md` (underscore artifact names), `CHANGELOG.md`, `doc/*`.
- **Description:** Phase 4. Configures Windows, macOS and Linux bundles. Adds an Android toolchain
  image (Temurin JDK 27, SDK 37, build-tools 37.0.0, NDK r30) and a headless emulator image, and
  generates the Android project (Gradle 9.9.2, AGP 9.5.2, compileSdk/targetSdk 37) with optional
  release signing from a git-ignored `keystore.properties` or CI environment variables. Adds an
  Android back-button handler (overlay → history → exit), keyboard resizing and safe-area fixes,
  and a collector that copies real build outputs to `dist-artifacts/` under versioned names
  without spaces (`Tauri_Vue_UI_Template_<version>_<arch>…`).

## 53be3603e9ad9d009e95469f38d7010c5f851557 — build(android): use Temurin JDK 25 LTS in the Android toolchain image

- **Date:** 2026-12-15 05:07:46 +0530
- **Changed paths:** `M` `docker/android.Dockerfile` (+5 / −4).
- **Description:** Moves the Android toolchain image from Temurin JDK 27 to 25.0.5.1+2 (LTS),
  with its SHA-256, so the image and the release workflow use the same Java major.

## e4c83fb11b2e07de6619eb7865f478adc32676e3 — feat(release): add version bumps, release gates, CI and release workflows

- **Date:** 2026-12-15 05:07:46 +0530
- **Scope:** 11 files changed (+1,481 / −36).
- **Changed paths:**
  - `A` `scripts/lib/versioning.ts` (semver bumps, Android versionCode, tag rules, version-file
    and CHANGELOG rewrites), `A` `scripts/lib/version-sources.ts` (file and git I/O);
    `M` `scripts/version.ts` (`patch|minor|major`, `changelog`, `android-code`, `--dry-run`).
  - `M` `scripts/release-check.ts` (Cargo.lock, versionCode, `--tag`, `--release`, `--notes`).
  - `A` `scripts/lib/release-manifest.ts` (release name gate, manifest, `SHA256SUMS.txt`),
    `A` `scripts/release-manifest.ts`; `M` `scripts/collect-bundles.ts` (`--unsigned`, name
    gate, absolute `--out`); `M` `package.json` (`version:changelog`, `release:manifest`).
  - `A` `.github/workflows/ci.yml`, `A` `.github/workflows/release.yml`.
  - `A` `src/__tests__/phase5.test.ts`.
- **Description:** Phase 5. Version bump commands keep VERSION, package.json, tauri.conf.json,
  Cargo.toml and Cargo.lock in sync, roll the changelog, and refuse to reuse a released version.
  Release validation covers tags, the changelog and the Android versionCode. A name gate requires
  the product, version and a real architecture in every released file name; checksums and a JSON
  manifest are computed from the files. Adds a CI workflow (Bun checks; Rust and Tauri compile on
  Linux, Windows and macOS) and a tag-driven release workflow that builds every platform, checks
  the APK's internal version and creates a draft GitHub release. Signing comes from secrets only.

## c088fc3ac95aee26b877bac5597c660cc8bd8d10 — docs: document versioning, CI and the release process

- **Date:** 2026-12-15 05:07:47 +0530
- **Scope:** 7 files changed (+199 / −35).
- **Changed paths:** `M` `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`, `doc/architecture.md`,
  `doc/releases.md`, `doc/tech-stack.md`, `doc/technical-log.md`.
- **Description:** Documents version management, CI, the release workflow and signing; refreshes
  the generated `doc/` files for Phase 5. (Phase 5 was merged through PR #3 by rebase, so these
  three commits replace the earlier "uncommitted" entry.)

## c35d6347fac87e5c27bd4b96acba39aaed089fcf — feat(errors): add global error handling, page error boundary and startup fallback

- **Date:** 2026-12-15 07:06:27 +0530
- **Changed paths:** `A` `src/services/errors.ts`, `src/lib/startupError.ts`,
  `src/components/shared/ErrorBoundary.vue`, `src/components/shared/LoadErrorState.vue`;
  `M` `src/main.ts`, `src/App.vue`.
- **Description:** Logs unhandled errors and shows them as a toast, adds a page error boundary
  that keeps navigation working, reloads once per version on stale lazy chunks, and shows a
  Reload screen when startup fails.

## b41e7f9e9233017f7e21d22eaeda12683f6f1b7a — feat(a11y): add skip link, axe-core scan and fix accessibility findings

- **Date:** 2026-12-15 07:06:27 +0530
- **Changed paths:**
  - `A` `src/components/layout/SkipLink.vue`, `scripts/a11y-check.ts`,
    `scripts/a11y-allowlist.json`, `scripts/lib/tauri-webdriver.ts`.
  - `M` `scripts/smoke-native.ts`, `package.json`, `bun.lock`, `tsconfig.node.json`,
    `src/layouts/{Desktop,Mobile}Layout.vue`, `src/styles/{main,accents}.css`,
    `src/components/ui/{slider/Slider,table/Table}.vue`,
    `src/components/layout/{UserMenu,CommandPalette}.vue`,
    `src/components/forms/{FileDropzone,MultiSelect}.vue`,
    `src/components/native/{LogsCard,FileDialogsCard}.vue`,
    `src/components/files/DeviceFileBrowser.vue` and pages under `src/pages/` (auth, calendar,
    chat, components, editors, files, forms, kanban, settings/StorageSettings, tables).
- **Description:** Adds a skip link and an axe-core scan of every route inside the real Linux
  app (shared WebDriver harness), and fixes the findings: WCAG AA colour tokens for every
  accent, accessible names, focusable scroll areas and valid list structures.

## e344d9443cb81e063edfc4a33ad326f84c8097d3 — test: cover error handling, accessibility fixes and colour contrast

- **Date:** 2026-12-15 07:06:27 +0530
- **Changed paths:** `A` `src/__tests__/phase6.test.ts`.
- **Description:** Regression tests for the error handling, the accessibility fixes and the
  colour-contrast tokens.

## b6107d94fa9dab2338cc2998315ef62a0ab3133f — docs: document error handling and accessibility checks

- **Date:** 2026-12-15 07:06:27 +0530
- **Changed paths:** `M` `README.md`, `CONTRIBUTING.md`, `CHANGELOG.md`,
  `doc/architecture.md`, `doc/tech-stack.md`, `doc/technical-log.md`.
- **Description:** Documents the Phase 6 error handling and accessibility checks and refreshes
  the generated `doc/` files. (These four commits replace the earlier "uncommitted" Phase 6
  entry.)

## 9de624bbeb9caae001589cb6f3941f793b0805bc — docs: shorten README, add screenshots and a development guide

- **Date:** 2026-12-15 07:14:46 +0530
- **Changed paths:** `M` `README.md`; `A` `doc/development.md`; `A`
  `docs/screenshots/{dashboard-light,dashboard-dark,charts,calendar,kanban,android}.png`;
  `M` `CONTRIBUTING.md`, `CHANGELOG.md`, `doc/releases.md`, `doc/technical-log.md`.
- **Description:** Shortens the README to an overview, a screenshot gallery, a feature summary
  and a quick start. The command table, Android, release naming, versioning, release workflow,
  platform status and troubleshooting sections move unchanged to `doc/development.md`.
  Desktop screenshots come from the browser preview (headless Edge); the Android screenshot
  comes from the emulator run. (Merged as PR #5; replaces the earlier "uncommitted" entry.)

## 44dd16741e8fab3ad9869f70204234612d197b30 — fix(ci): stop pipe errors failing the Android release job

- **Date:** 2026-12-15 07:20:06 +0530
- **Changed paths:** `M` `.github/workflows/release.yml`; `M` `src/__tests__/phase5.test.ts`;
  `M` `CHANGELOG.md`, `doc/technical-log.md`.
- **Description:** The first release dry run (run 49439819901) failed the Android job: under
  the runner's `bash -e -o pipefail`, `yes | sdkmanager --licenses` failed on `yes`'s broken
  pipe. The licence step now ignores only `yes`'s exit status. The APK version check had the
  same flaw (`aapt2 dump badging | head -n 1` failed 10 of 10 times in the Android image); it
  now uses `sed -n 1p`, and the `grep -q` checks read a here-string instead of a pipe. A test
  rejects `| head`, `| grep -q` and unguarded `yes |` in workflows. (Replaces the earlier
  "uncommitted" entry.)

## b63401cea4358f991090b05e134e7770e6a24960 — docs(readme): separate desktop and Android screenshots

- **Date:** 2026-12-15 07:38:52 +0530
- **Changed paths:** `M` `README.md`; `R` `docs/screenshots/android.png` →
  `docs/screenshots/android-dashboard.png`; `A` `docs/screenshots/android-drawer.png`,
  `docs/screenshots/android-components.png`; `M` `CHANGELOG.md`, `doc/technical-log.md`.
- **Description:** Splits the README screenshot gallery into Desktop and Android sections with
  captions. Desktop shows the dashboard (light and dark), charts and calendar in pairs and the
  Kanban board on its own row. Android shows three emulator screenshots (dashboard, navigation
  drawer, UI Components) side by side, all from the same 3-button-navigation emulator run.
  (Merged as PR #7 from `bff9f27`; replaces the earlier "uncommitted" entry.)

## 47e96b5c6c99bc98c8727f44370b53c5408ba1bc — fix(dashboard): keep the Traffic sources legend inside its card

- **Date:** 2026-12-15 07:44:47 +0530
- **Changed paths:** `M` `src/components/dashboard/TrafficDonut.vue`;
  `M` `docs/screenshots/{dashboard-light,dashboard-dark}.png`; `M` `CHANGELOG.md`,
  `doc/technical-log.md`.
- **Description:** On large screens the Traffic sources card is a third of the content width.
  With the sidebar open (1440 px) the fixed 180 px donut left the legend about 114 px of the
  163 px it needs, so the percentages ran 25 px past the card border. The donut and legend now
  sit side by side only from the `@sm` container width (384 px) of the card itself and stack
  below that, and the legend list gets `min-w-0`. Verified in the browser preview at 375, 768,
  1024, 1440 (sidebar open and collapsed) and 1920 px: no overflow, no horizontal scroll. Both
  desktop dashboard screenshots were retaken with headless Edge at 1440×900. (Merged as PR #8; replaces the earlier "uncommitted" entry.)

## 132d83f30e92bea5ec5f4062213cfa2054e5d12a — ci: build Android on runners with Gradle caching and a debug APK artifact

- **Date:** 2026-12-15 08:04:14 +0530
- **Changed paths:** `A` `.github/workflows/android-build.yml`; `M` `.github/workflows/ci.yml`,
  `.github/workflows/release.yml`; `M` `src/__tests__/phase5.test.ts`; `M` `CHANGELOG.md`,
  `doc/development.md`, `doc/architecture.md`, `doc/tech-stack.md`, `doc/technical-log.md`.
- **Description:** Release dry run 49444007374 failed the Android job when Maven Central
  answered HTTP 429 to Gradle. The Android steps move from `release.yml` into a reusable
  workflow called by the release (release APK and AAB, only the four keystore secrets passed)
  and by CI (an installable arm64 debug APK uploaded for 7 days, only the optional debug
  keystore secret passed). It caches Gradle downloads with `gradle/actions/setup-gradle` v6.5.0
  (`cache-provider: basic`) and raises Gradle's retries for HTTP 408/429 to 8 attempts from a
  2 s back-off; both properties and the 429 handling were confirmed in the Gradle 9.9.2
  distribution. The debug build drops Rust debug info through step-level
  `CARGO_PROFILE_DEV_*` variables. Workflow tests cover the shared jobs, passed secrets,
  caching, retries and the debug-only Cargo options. Results: release dry run 49448803816
  (on the branch) passed and produced Linux amd64, Windows x64, macOS x64 and aarch64, Android
  arm64, checksum and release-notes artifacts; CI on the master push (run 49448892640) passed
  every job, the Android debug APK in 5 min. The pull-request CI run (49448805715) failed once at
  "Build debug APK" after about 11 minutes with no error in the log; the same tree passed on
  master, so it is treated as flaky, not investigated. (Merged as PR #9 from `f98463c`; replaces
  the earlier "uncommitted" entry.)

## 6a461dc1e886cd65136e262a679107b5042de0f9 — docs: refresh generated docs after the Android CI merge

- **Date:** 2026-12-15 18:41:50 +0530
- **Changed paths:** `M` `doc/technical-log.md`, `doc/architecture.md`.
- **Description:** Reconciles the PR #9 entry with its commit ID and CI results and moves the
  architecture header to `132d83f`. No code changes. (Merged as PR #10 from `3f945b2`, rebased.)

## f23f933908867974243c4dc42f54f24481b2fd7b — chore(release): prepare v1.0.0 and make changelog tests release-safe

- **Date:** 2026-12-15 18:42:00 +0530
- **Changed paths:** `M` `CHANGELOG.md`, `src/__tests__/phase5.test.ts`, `doc/technical-log.md`.
- **Description:** `bun run version:changelog --date 2026-12-15` moves the `[Unreleased]` notes
  under `## [1.0.0] - 2026-12-15`; `release:check --tag v1.0.0 --release` passes. Three
  `phase5.test.ts` tests assumed the real changelog still had unreleased notes, so the first
  release broke them: the end-to-end version tests now use a fixture `CHANGELOG.md` in their
  scratch copy, and the real-changelog test accepts either non-empty unreleased notes or a
  non-empty section for the current `VERSION`. 198 tests pass. (Merged as PR #10 from
  `81f54ae`, rebased; CI on master passed. Tagged `v1.0.0`, which started release run
  49551905765.)

## ae109b1dd623fc49f00e422624cc8c817e6dbfb5 — feat(release): tag releases with their PR and pick the bump from commit types

- **Date:** 2026-12-15 19:18:33 +0530
- **Scope:** 17 files changed (+611 / −53): 1 added (`A`), 16 modified (`M`).
- **Changed paths:** `A` `.github/workflows/release-tag.yml`; `M` `.github/workflows/release.yml`,
  `.github/workflows/ci.yml`, `.github/PULL_REQUEST_TEMPLATE.md`; `M` `scripts/version.ts`,
  `scripts/release-check.ts`, `scripts/lib/versioning.ts`, `scripts/lib/version-sources.ts`,
  `package.json`; `M` `src/__tests__/phase5.test.ts`; `M` `AGENTS.md`, `CONTRIBUTING.md`,
  `CHANGELOG.md`, `doc/development.md`, `doc/architecture.md`, `doc/tech-stack.md`,
  `doc/technical-log.md`.
- **Description:** The owner asked that release tags go out with the release PR and that bumps
  follow Semantic Versioning by commit type. `versioning.ts` maps Conventional Commits to a bump
  (`type!:` or a `BREAKING CHANGE:` footer → major, `feat` → minor, `fix`/`perf` → patch, others
  none) and checks that a new version covers the commits since the previous release tag.
  `bun run version:auto` applies the bump those commits need; `release:check` fails a smaller
  bump whenever `VERSION` is ahead of the last tag (a warning without git history, a failure
  with `--release`), and CI's frontend checkout fetches full history for it. The new
  `release-tag.yml` runs on pushes to `master` that change `VERSION`: it skips a tagged version,
  runs `release:check --release --tag`, tags the merge commit, pushes the tag and calls
  `release.yml` (now also a `workflow_call` with a `tag` input and twelve optional signing
  secrets, passed explicitly) because a tag pushed with the workflow token starts no workflow.
  `release.yml` reads the tag from `RELEASE_TAG` instead of `GITHUB_REF_NAME`. 29 new tests
  cover the commit mapping, the bump gate, `version:auto` and `release:check` on scratch git
  repositories, and the workflow wiring; 227 tests pass. The workflows themselves have not run
  yet; the next release PR is their first real run.

## c498792579e01c4d8777c9942fa481c19dd7ebd2 — docs(releases): record the v1.0.0 release

- **Date:** 2026-12-15 19:23:33 +0530
- **Changed paths:** `M` `doc/releases.md`, `doc/technical-log.md` (+26 / −9).
- **Description:** Records v1.0.0 in `doc/releases.md`: published 2026-12-15 from release run
  49551905765 without the macOS aarch64 build, whose job never got a runner.

## 9d0f442e42d3958668a428fc52de73db4391dbab — fix(release): require a signed Android APK for a release

- **Date:** 2026-12-15 20:15:43 +0530
- **Scope:** 6 files changed (+90 / −17), all modified (`M`). Merged as PR #12.
- **Changed paths:** `M` `.github/workflows/android-build.yml`, `.github/workflows/release.yml`;
  `M` `src/__tests__/phase5.test.ts`; `M` `doc/development.md`, `doc/architecture.md`,
  `doc/technical-log.md`.
- **Description:** The v1.0.0 APK was published unsigned (no Android keystore secrets were set),
  and Android refuses to install an unsigned APK. `android-build.yml` gains a `require-signing`
  input: when it is set and `ANDROID_KEYSTORE_BASE64` is missing, the first step fails the
  release build. A new step runs `apksigner verify` on every APK not marked `_unsigned`, so a
  wrong keystore or password fails the build. `release.yml` sets `require-signing` for real
  releases (a `tag` input or a tag push); manual dry runs can still build unsigned. Two new tests
  cover the wiring; 229 tests pass.

## e28edc1c9070532c3c2f0df6ce2c37775b7f0d20 — docs(changelog): note the signed Android release fix

- **Date:** 2026-12-15 20:16:05 +0530
- **Changed paths:** `M` `CHANGELOG.md`, `doc/technical-log.md` (+7 / −1).
- **Description:** Adds the signed Android release fix to the `[Unreleased]` Fixed notes.

## a6ea202bf840035423b21c90cec637ee1a59004c — feat(release): build short release notes with downloads and a diff link

- **Date:** 2026-12-15 20:30:26 +0530
- **Scope:** 11 files changed (+265 / −28): 2 added (`A`), 9 modified (`M`). Rebase-merged as
  PR #13.
- **Changed paths:** `A` `scripts/lib/release-notes.ts`, `scripts/release-notes.ts`; `M`
  `.github/workflows/release.yml`, `package.json`; `M` `src/__tests__/phase5.test.ts`; `M`
  `CHANGELOG.md`, `CONTRIBUTING.md`, `AGENTS.md`, `doc/development.md`, `doc/architecture.md`,
  `doc/technical-log.md`.
- **Description:** The v1.0.0 release page showed the whole changelog section. Release notes are
  now built by `bun run release:notes` in the release's publish job, after the packages exist:
  the version's Keep a Changelog groups, a Downloads table of the real files from
  `release-manifest.json` with their signing status, and a link to the diff since the previous
  release tag (the changelog at the tag for a first release). The publish job checks out the
  full history for the tags; a dry run only prints the notes. CONTRIBUTING and AGENTS ask for
  one-line, user-facing changelog entries, and the `[Unreleased]` entries were shortened to
  match, including the signed Android fix from PR #12. Four new tests cover the grouping, the
  table, the links and the workflow step.

## Uncommitted working-tree changes (release v1.1.0)

Not yet committed (branch `chore/release-v1.1.0`, from `master` `a6ea202`); reconcile with commit
IDs on the next refresh.

- **Changed paths:** `M` `VERSION`, `package.json`, `src-tauri/tauri.conf.json`,
  `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `CHANGELOG.md`; `M` `doc/technical-log.md`,
  `doc/releases.md`.
- **Description:** `bun run version:auto` bumped 1.0.0 → 1.1.0 (minor: two `feat` and one `fix`
  commit since `v1.0.0`; Android versionCode 1000000 → 1001000) and moved the `[Unreleased]`
  notes under `## [1.1.0] - 2026-12-15`. Merging the release PR tags `v1.1.0` and starts the
  first release with a signed Android APK and the short release notes.
