# Contributing to Cuneva

Thanks for helping. This guide explains the ways to take part, how to set up the project, the rules
every change follows and how to open a pull request.

By taking part you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report security
issues privately as described in [SECURITY.md](SECURITY.md), never in a public issue.

## Ways to help

You do not need to write code:

- **Report a bug** or **suggest an improvement** with the
  [issue forms](https://github.com/vanam-san/cuneva/issues/new/choose). Leave out real names,
  amounts, bank statements and backup files; issues are public.
- **Tell us about an import that goes wrong.** Banks differ. A small file with invented rows in the
  same layout is the most useful thing you can attach.
- **Improve the documents.** A sentence that confused you is worth fixing.
- **Test on your device,** above all on tablets and older Android versions, and say what you saw.

## Quick start

1. Install Docker with Linux containers.
2. Fork and clone the repository.
3. In PowerShell, from the repository folder:

   ```powershell
   ./scripts/docker.ps1 -Build
   ./scripts/docker.ps1 bun install
   ./scripts/docker.ps1 -Ports bun run dev
   ```

4. Open <http://localhost:1420>. The browser preview keeps its own test records, so nothing you do
   there touches the app on your phone.

Most changes to the screens can be made and tested this way, without Android tools. The
[README](README.md#build-it-yourself) has the commands for Linux.

## Before you start

- **Bugs and features:** search the [issues](https://github.com/vanam-san/cuneva/issues)
  first. For anything larger than a small fix, open an issue to agree on the approach before
  writing code.
- **Scope:** [PROJECT_SHEET.md](PROJECT_SHEET.md) defines what Cuneva does, and
  [DEVELOPMENT_PHASES.md](DEVELOPMENT_PHASES.md) the order it is built in. [AGENTS.md](AGENTS.md)
  holds the project rules in condensed form; they apply to human contributors as well as AI coding
  agents.

## Toolchain

**Bun is the only JavaScript runtime, package manager and script runner.** Do not use Node.js,
npm, npx, pnpm or yarn, and do not commit `package-lock.json`, `pnpm-lock.yaml` or `yarn.lock`.
The pinned Bun version is in [`.bun-version`](.bun-version).

You can work in one of two ways:

- **Docker (no host toolchain):** Docker with Linux containers. Every command runs through
  [`scripts/docker.ps1`](scripts/docker.ps1), for example `./scripts/docker.ps1 bun run test`.
  The script calls `docker compose run --rm dev <command>`, which also works on its own.
- **Native host:** Bun (see `.bun-version`), Rust (see `rust-version` in `src-tauri/Cargo.toml`) and
  the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) (JDK, Android
  SDK and NDK). The Docker route needs none of these.

See the [development guide](docs/development.md#commands) for the full command table.

## Workflow

1. Fork the repository (or create a branch if you have write access). Branch from `master` with a
   short descriptive name, for example `feat/budget-filters` or `fix/sidebar-overflow`.
2. Make a focused change. Avoid unrelated refactoring or formatting churn.
3. Add or update tests for behaviour you change.
4. Run every check below and make sure it passes.
5. Update documentation: the matching page of the [website](website/src/content/docs/guide/) for
   anything users can see, the README if its summary changes, the `[Unreleased]` section of
   [CHANGELOG.md](CHANGELOG.md), and the affected files in [`docs/`](docs/). The changelog becomes
   the GitHub release notes, so write it for people who use the app: one line per change, under
   `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed` or `Security`. Leave out tests, CI,
   documentation and agent files; the commits record those.
6. Open a pull request using the template.

### Checks

Run these before opening a pull request (prefix each with `./scripts/docker.ps1` when using
Docker):

```bash
bun run lint
bun run typecheck
bun run test
bun run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

For a change to the website or a document it copies in, also run these in `website/` (the
[development guide](docs/development.md#website) has the Docker commands):

```bash
bun run check
bun run build
```

Do not skip, weaken or delete tests to make a check pass.

### Commit messages and pull request titles

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>[optional scope]: <description>
```

Common types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci` and `chore`.
Examples: `feat(charts): add export to SVG`, `fix(import): read dates with two-digit years`. Mark
breaking changes with `!` or a `BREAKING CHANGE:` footer. Pull request titles use the same format.

## Project rules

- **Dependencies:** add them with `bun add` / `bun add -d` (JavaScript) or `cargo add` (Rust) so
  the lockfiles stay consistent. Avoid new dependencies when existing ones already cover the need.
- **Files you should not edit by hand:**
  - `bun.lock` and `src-tauri/Cargo.lock`, which are updated by Bun and Cargo.
  - `src-tauri/gen/`, which is generated by the Tauri CLI.
  - `src/components/ui/`, which holds shadcn-vue components. Add them with
    `bunx --bun shadcn-vue@latest add <component>`; adapt them in wrapper components where
    possible. Two carry small, commented project changes that must be kept when re-adding
    them: `slider/Slider.vue` (thumbs receive the `aria-label`) and `table/Table.vue`
    (focusable scroll container).
- **Version:** `VERSION` is the single source of truth. Never edit version numbers in
  `package.json`, `tauri.conf.json`, `Cargo.toml` or `Cargo.lock` by hand; use
  `bun run version:auto` (or `version:patch|minor|major`; each also moves the `[Unreleased]`
  changelog notes under the new version) and check with `bun run release:check`.
- **Which bump:** the project follows [Semantic Versioning](https://semver.org/), and the bump
  comes from the commit types since the last release: a breaking change (`type!:` or a
  `BREAKING CHANGE:` footer) → **major**, `feat` → **minor**, `fix` or `perf` → **patch**. Other
  types alone need no release. `bun run version:auto` picks it for you, and CI refuses a release
  PR whose bump is smaller than its commits need.
- **Releases:** a maintainer opens a release PR (`bun run version:auto`, title
  `chore(release): vX.Y.Z`). Merging it tags the merge commit `vX.Y.Z` automatically
  (`release-tag.yml`), and the release workflow builds the Android, Windows and Linux apps and creates a draft GitHub
  release for a maintainer to publish; see the [development guide](docs/development.md#releases).
  Do not push release tags by hand. Never reuse or overwrite a released version.
- **CI:** `.github/workflows/ci.yml` runs on every pull request. Workflows use Bun only (no
  Node, npm or other package-manager setup), and actions are pinned to commit SHAs.
- **Platforms:** Cuneva targets Android, Windows and Linux (D31). Keep layouts free of horizontal
  overflow at 375 px, check the sidebar layout of a wide window too, and make sure native features
  degrade gracefully in the browser preview. A backup must restore on every platform.
- **Native code:** native work belongs in Rust commands under `src-tauri/src/`. Grant only the
  capabilities a feature needs in `src-tauri/capabilities/`.
- **Data:** use migrations and parameterized queries for SQLite. Core features must work offline.
- **Local only:** no network calls at runtime and no remote content. The CSP and capability tests
  in `src/__tests__/phase3.test.ts` fail if a remote origin or a broad permission is added.
- **Secrets:** never commit signing keys, keystores, `.env` files or credentials.
- **Accessibility:** controls need labels, keyboard access and visible focus. Provide loading,
  error and empty states. Icon-only buttons need an `aria-label` (a unit test enforces this).
  See [Accessibility checks](#accessibility-checks).
- **Errors:** handle expected failures where they happen: show the message inline
  (for a page, `LoadErrorState` with Try again) or as a toast. Anything
  left unhandled reaches the global handler in `src/services/errors.ts`, which logs it and shows
  a toast. A page that fails to render is replaced by an error card while navigation keeps
  working. Never swallow an error silently.

### Accessibility checks

The automated scan runs axe-core (WCAG 2.1 A and AA) in the real Android WebView on the
emulator: every route, at phone and tablet size, in light and dark mode, together with a smoke
check (each route renders, fits the screen and logs no errors). It needs a debug APK and the
emulator container:

```bash
docker compose --profile android run --rm android bun run build:android:debug
# then, in the android-emulator container with the emulator booted and the APK installed:
bun run emulator:check
```

Serious and critical findings fail the run; the report is written to
`test-results/emulator-check/report.json`. See the [development guide](docs/development.md#android). Only add an entry to
[`scripts/a11y-allowlist.json`](scripts/a11y-allowlist.json) for a problem inside a third-party
widget that this project cannot fix, and always give the reason.

An automated scan finds only part of all problems. For a change to UI, also check by hand:

1. **Tab order:** Tab through the page. Focus moves in reading order, every control is reachable
   and the focus ring is visible. The first Tab shows "Skip to content".
2. **Overlays:** dialogs, drawers, menus and the command palette trap focus, close with Escape,
   and return focus to the control that opened them.
3. **Names and states:** TalkBack announces each control's name, role and state, and
   status messages (toasts, form errors) are announced.
4. **Zoom and size:** at 200 % zoom and at 375 px wide there is no horizontal scrolling and no
   clipped content.
5. **Motion:** with "Reduce motion" on (system setting or Settings → General), nothing slides
   or animates needlessly.

### Adding a page

1. Add its entry to `src/config/navigation.ts`; the menu, routes and command palette are built
   from it.
2. Create the page component under `src/pages/<section>/` and map it in `src/router/pages.ts`.
3. Give it loading, error and empty states.
4. Add tests (the route loads, the main interactions work) under `src/__tests__/`.
5. Check it at 375 px and at tablet width.

### Adding a chart

1. Describe it in `src/config/charts.ts`: title, data source, and whether it takes a period and an
   account.
2. Draw it in `src/components/charts/chartViews.ts`, with a spoken label and a CSV export.
3. It then appears on its page and in the list of things to add to a dashboard. Update the
   snapshot in `src/__tests__/chart-exports.test.ts` and check that only your chart changed.

## Pull request review

A maintainer reviews every pull request. Expect questions or change requests; keep the
discussion on the pull request. Once approved and green, a maintainer merges it.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
