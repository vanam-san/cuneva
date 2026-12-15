# Coding agent instructions — Tauri Vue UI Template

These instructions apply to AI coding agents (and are a useful summary for human contributors)
working in this repository.

## Sources of truth

1. **General engineering baseline:** retrieve and follow
   <https://github.com/vanam-san/agents.md/blob/main/AGENTS.md>. If it cannot be accessed, report
   that instead of assuming its contents. This file overrides it where they differ.
2. **Product scope:** [PROJECT_SHEET.md](PROJECT_SHEET.md) lists every showcase section and its
   required features.
3. **Contributor workflow:** [CONTRIBUTING.md](CONTRIBUTING.md) and [README.md](README.md).
4. **Optional local documents:** maintainers may keep `MASTER_PROMPT.md`, `IMPLEMENTATION_PLAN.md`,
   `ACCEPTANCE_CHECKLIST.md`, `RELEASE_SPEC.md` and `PROJECT_STATUS.md` in their working copy.
   They are git-ignored. If present, read them as well and keep `PROJECT_STATUS.md` updated after
   each phase with commands, outcomes and blockers. If absent, this file is sufficient.

When documents conflict, the mandatory Bun rules below win; report any unresolved conflict.

## Working rules

- Inspect the repository before editing. Preserve existing user changes.
- Implement real, working files and features — not proposals, placeholder pages or TODO stubs.
- Keep the workspace buildable after every change; fix errors before moving on.
- Never invent build results, test results, artifacts or checksums. Only claim what was run.
- Do not commit, push, tag or publish without the owner's explicit authorization. A release tag
  goes out with its release PR: approving and merging the release PR is the authorization for its
  tag (see "Versioning and releases"). Never push a release tag by hand in a separate step.
- Keep secrets and signing material out of source control.
- Refresh the generated `doc/` folder (architecture, technical log, tech stack, releases) as part
  of any change that affects it.

## Bun toolchain (mandatory)

- Bun is the **only** JavaScript runtime, package manager and script runner. Never use Node.js,
  npm, npx, pnpm or yarn, and never add their setup steps to CI.
- Commit only `bun.lock` for JavaScript, plus `src-tauri/Cargo.lock` for Rust.
- Bun is pinned in `.bun-version`, `package.json` `packageManager`, the Docker image and CI. Use
  `bun install --frozen-lockfile` in CI.
- `bunfig.toml` sets `run.bun = true` so package binaries run under Bun. If a tool does not work
  under Bun, replace it or report a blocker — do not fall back to Node.
- Rust/Cargo and the platform SDKs (Android SDK/NDK, Gradle, Xcode, MSVC) remain responsible for
  native builds.
- The host may have no toolchain installed. Use the Docker toolchain (`compose.yaml`,
  `scripts/docker.ps1`) rather than installing tools on the host.

## Architecture

- One shared Vue 3 + TypeScript (strict) frontend for desktop and Android, with adaptive
  `DesktopLayout` / `MobileLayout`. Do not create separate frontend projects.
- Reusable UI lives in `src/components` (shadcn-vue primitives in `src/components/ui`, added with
  the shadcn-vue CLI). Pages in `src/pages`, state in Pinia stores, routes in `src/router`.
- Native work belongs in Rust (`src-tauri/src/commands`, `database`, `services`, `models`).
  Keep frontend and backend responsibilities separate.
- Tauri capabilities follow least privilege. Desktop-only features must be gated so they never
  crash on Android, and must still degrade gracefully in a plain browser preview.
- SQLite access uses migrations and parameterized queries only. Core features work offline.
- Demo-only features (authentication, chat, simulated integrations) must be clearly labelled.

## Quality bar

No broken navigation, dead buttons, TypeScript or Rust errors, unnecessary console errors,
mobile horizontal overflow, missing icons or hard-coded secrets. Provide loading, error and empty
states, accessible labels and keyboard navigation.

Before declaring work complete, run (natively or through `scripts/docker.ps1`):

```bash
bun run lint
bun run typecheck
bun run test
bun run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Delivery phases

| Phase | Work | Exit gate |
|---|---|---|
| 0 | Inspect workspace and toolchains, pin Bun | Baseline recorded |
| 1 | Scaffold, Tailwind, shadcn-vue, router, Pinia, themes, adaptive layouts | Frontend build passes; native launch where available |
| 2 | Every showcase section in PROJECT_SHEET.md with deterministic demo data | Interactive routes, mobile checks, tests |
| 3 | SQLite migrations and CRUD, native commands, capabilities, platform adapters | Persistence and native smoke tests |
| 4 | Windows/macOS/Linux packaging, Android init and mobile UX | Available builds verified; missing runners documented |
| 5 | Version scripts, release validation, CI and release workflows | Version-sync and manifest tests; workflows configured |
| 6 | Accessibility, error handling, regression tests, documentation | Acceptance criteria reviewed with evidence |

## Versioning and releases

- `VERSION` is the single source of truth. It is synchronized to `package.json`,
  `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (and `Cargo.lock`) and Android
  `versionName`/`versionCode`. Android `versionCode` must always increase.
- Follow [Semantic Versioning](https://semver.org/). The bump comes from the Conventional Commits
  since the last `vX.Y.Z` tag; the largest one wins:

  | Commits since the last release | Bump | From 1.2.3 |
  |---|---|---|
  | breaking change: `type!:` or a `BREAKING CHANGE:` footer | major | 2.0.0 |
  | `feat` | minor | 1.3.0 |
  | `fix` or `perf` | patch | 1.2.4 |
  | only `docs`, `chore`, `ci`, `test`, `refactor`, `build`, `style` | none needed | — |

- Release flow: on a branch, run `bun run version:auto` (it picks the bump above, updates every
  version file and rolls the changelog; `--dry-run` previews), and open a release PR titled
  `chore(release): vX.Y.Z`. CI's `release:check` fails a bump smaller than the commits need.
  When the PR merges, `.github/workflows/release-tag.yml` re-runs the release gate, tags the merge
  commit `vX.Y.Z` and calls `release.yml`, which creates a **draft** release for the owner to
  publish. The tag therefore goes out with the PR; do not tag separately.
- Release notes are built by `bun run release:notes`: the version's CHANGELOG groups, a Downloads
  table from the release manifest and a link to the diff since the previous tag. Write
  `CHANGELOG.md` entries for app users, one line each; tests, CI, docs and agent files stay out
  of it (see CONTRIBUTING.md).
- `bun run version:patch|minor|major` remain for a deliberately larger bump; `bun run
  release:check` still refuses one that is too small. Never silently overwrite, move or delete an
  existing release or tag.
- Every distributed artifact includes the version and real architecture in its filename, for
  example `Tauri_Vue_UI_Template_1.0.0_x64-setup.exe`, `Tauri_Vue_UI_Template_1.0.0_amd64.AppImage`
  or `Tauri_Vue_UI_Template_1.0.0_arm64-v8a.apk` (underscores, no spaces; `bun run bundles:collect`
  produces them). Never publish generic names such as
  `setup.exe` or `app.apk`.
- Release gates: the tag matches `VERSION`; the bump covers the commits since the last tag; all
  version files agree; only real build outputs are
  collected; SHA256 checksums and the JSON release manifest are computed from those outputs; a
  failed target fails the release instead of publishing a fake or empty artifact; signing
  credentials come only from CI secrets; debug and signed builds are clearly distinguished.
- If a platform cannot be built in the current environment, configure its CI job and document
  exactly what remains untested.

## Commits and pull requests

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for commit messages and
PR titles, and follow [.github/PULL_REQUEST_TEMPLATE.md](.github/PULL_REQUEST_TEMPLATE.md).
