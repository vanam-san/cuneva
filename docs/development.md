# Development guide

Commands, Android and desktop builds, the website, versioning, releases and troubleshooting. Start with the
[README](../README.md) for an overview and the quick start.

Cuneva ships for Android, Windows and Linux. Checks and tests run in the Linux `dev` container.

## Commands

| Task | Native host | Docker (PowerShell) |
|---|---|---|
| Build toolchain image | — | `./scripts/docker.ps1 -Build` |
| Install dependencies | `bun install` | `./scripts/docker.ps1 bun install` |
| Dev server (http://localhost:1420) | `bun run dev` | `./scripts/docker.ps1 -Ports bun run dev` |
| Production frontend build | `bun run build` | `./scripts/docker.ps1 bun run build` |
| Preview build | `bun run preview` | — |
| Lint | `bun run lint` | `./scripts/docker.ps1 bun run lint` |
| Type check | `bun run typecheck` | `./scripts/docker.ps1 bun run typecheck` |
| Unit tests | `bun run test` | `./scripts/docker.ps1 bun run test` |
| Rust format, lint, tests | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (in `src-tauri/`) | `./scripts/docker.ps1 sh -c "cd src-tauri && cargo test"` |
| Show version | `bun run version:show` | `./scripts/docker.ps1 bun run version:show` |
| Bump version (see [Versioning](#versioning)) | `bun run version:patch` / `version:minor` / `version:major` | `./scripts/docker.ps1 bun run version:patch` |
| Check version sync | `bun run release:check` | `./scripts/docker.ps1 bun run release:check` |
| Collect bundles with release names | `bun run bundles:collect` | `./scripts/docker.ps1 bun run bundles:collect` |
| Checksums + release manifest | `bun run release:manifest` | `./scripts/docker.ps1 bun run release:manifest` |
| Release notes (from the manifest) | `bun run release:notes --repo owner/name` | `./scripts/docker.ps1 bun run release:notes --repo owner/name` |
| Build Android toolchain image | — | `./scripts/docker.ps1 -Android -Build` |
| Android release APK + AAB (arm64), collected with checksums | `bun run build:android` | `./scripts/docker.ps1 -Android bun run build:android` |
| Android debug APK (emulator, x86_64), collected | `bun run build:android:debug` | `./scripts/docker.ps1 -Android bun run build:android:debug` |
| Linux packages (x86_64), collected | `bun run build:desktop linux` | `./scripts/docker.ps1 bun run build:desktop linux` |
| Build Windows cross-compile image | — | `./scripts/docker.ps1 -Windows -Build` |
| Windows installer (x64), collected | `bun run build:desktop windows` | `./scripts/docker.ps1 -Windows bun run build:desktop windows` |
| Smoke and accessibility check on the emulator | `bun run emulator:check` | in the `android-emulator` container, after booting the emulator and installing the debug APK (see [Android](#android)) |
| Android dev on a device | `bun run tauri android dev` | not available (no device access from the container) |

How the Docker setup works:

- `node_modules`, the Cargo caches and `src-tauri/target` live in Docker volumes, so Linux
  binaries never mix with host files.
- `build:android` and `build:desktop` copy the finished packages to `dist-artifacts/` under release names. It never
  overwrites a file there: move earlier packages away first.

The [architecture](architecture.md) page explains where things are in the code.

## Android

The Android project is in `src-tauri/gen/android` and is committed. Debug builds use the
`dev.vanam.cuneva.debug` app ID, so they install next to a release build.

- **Images:** the `android` service adds the JDK, SDK and NDK to the dev image (about 5 GB). The
  `android-emulator` service adds an Android 17 emulator (about 9 GB more) and needs `/dev/kvm`.
- **Manifest:** release builds remove the `INTERNET` permission, and nothing goes to Android's
  backup or a device-to-device copy. Debug builds keep `INTERNET` for `tauri android dev`.
- **Reminders after a restart:** `BootReceiver.kt` and `AlertReceiver.kt` set the alerts again from
  `alerts-plan.json` without the app being opened.
- **Emulator check:** `bun run emulator:check` clears the debug app's data, goes through setup,
  opens every page at phone and tablet size and runs axe-core in light and dark. Serious findings
  fail. The report and screenshots are in `test-results/emulator-check/`.
- **Local signing:** builds are unsigned unless you provide a keystore, in one of two ways:
  - `src-tauri/gen/android/keystore.properties` with `storeFile`, `storePassword`, `keyAlias` and
    `keyPassword`;
  - the variables `ANDROID_KEYSTORE_PATH`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and
    `ANDROID_KEY_PASSWORD`.

  Never commit a keystore or its passwords.
- **Regenerating the project:** after `tauri android init`, put back the project's own edits: the
  signing block and lint setting in `app/build.gradle.kts`, the manifest, `res/xml/data_extraction_rules.xml`,
  `src/release/AndroidManifest.xml` and the two receivers. Tests fail if one is missing.

## Windows and Linux

- **Linux packages** need a glibc at least as new as the one they were built with. Releases are built
  on Ubuntu 22.04 in CI; a local Docker build is newer, so use it for testing only. GitHub removes its
  `ubuntu-22.04` runner on 17 April 2027, with test outages from 23 March: move the Linux job in
  `desktop-build.yml` before then, or CI and every release will fail.
- **The Windows installer** is cross-compiled in the `windows-cross` image with cargo-xwin, which
  downloads the Microsoft CRT and SDK on first use (Microsoft's licence applies). CI builds it on
  Windows.
- **Not signed:** there is no certificate, so the names say `_unsigned` and Windows shows a warning.
- **Data folder:** `%APPDATA%\dev.vanam.cuneva` on Windows, `~/.local/share/dev.vanam.cuneva` on Linux.
- **Icons:** after changing `app-icon.svg`, run `bun run tauri icon src-tauri/app-icon.json` and keep
  `icon.ico` with the others.

## File names

A released file is named `Cuneva_<version>_<arch>[_unsigned][_debug]<ext>`, for example
`Cuneva_1.0.0_arm64-v8a.apk` or `Cuneva_1.0.0_x64_unsigned-setup.exe`. `bun run bundles:collect` names
the Android outputs this way, reading the ABI from the file, and with `--desktop` the Windows and Linux
ones. The release refuses any other name.

## Website

`website/` is the public site, <https://vanam-san.github.io/cuneva/>, built with
[Astro Starlight](https://starlight.astro.build/). It is a separate Bun project with its own
`package.json` and `bun.lock`, so nothing in it reaches the app.

```bash
docker compose run --rm dev bash -c "cd website && bun install"
docker compose run --rm -p 4321:4321 dev bash -c "cd website && bun run dev --host 0.0.0.0"
docker compose run --rm dev bash -c "cd website && bun run check && bun run build"
```

The dev server is at <http://localhost:4321/cuneva/>.

- **User guide:** `website/src/content/docs/guide/`. It is written here and nowhere else; update it
  with every change users can see. A new page also needs a line in the sidebar in
  `website/astro.config.ts`. Internal links start with `/cuneva/`.
- **Copied pages:** `website/scripts/sync-docs.ts` copies `PRIVACY.md`, `CHANGELOG.md` and
  `docs/{development,architecture,tech-stack}.md` in before each build and rewrites their
  links. The copies are git-ignored; edit the originals.
- **Screenshots** come from `docs/screenshots/`, shared with the README.
- **Checks:** a broken internal link fails the build.
- **Deployment:** `.github/workflows/website.yml` builds on pull requests and deploys from
  `master`. The repository needs **Settings › Pages › Source: GitHub Actions**.
- **Visit counting:** Umami, configured with `PUBLIC_UMAMI_SCRIPT_URL` and
  `PUBLIC_UMAMI_WEBSITE_ID`. The live site reads them from the GitHub repository variables; for a
  local build copy `website/.env.example` to `website/.env`. With either one empty the site has no
  tracking script. The script runs only on the live address and respects Do Not Track.

## Versioning

`VERSION` is the single source of truth. The version scripts copy it to `package.json`,
`src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`. The project follows
[Semantic Versioning](https://semver.org/), and the bump comes from the
[Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) since the last tag. The
largest one wins:

| Commits since the last release | Bump | From 1.2.3 |
|---|---|---|
| breaking change: `type!:` or a `BREAKING CHANGE:` footer | major | 2.0.0 |
| `feat` | minor | 1.3.0 |
| `fix` or `perf` | patch | 1.2.4 |
| only `docs`, `chore`, `ci`, `test`, `refactor`, `build`, `style` | none needed | — |

- `bun run version:auto` applies that bump and moves the `[Unreleased]` changelog notes under the
  new version. `--dry-run` previews it.
- `bun run version:patch|minor|major` makes a deliberately larger bump.
- `bun run version:changelog` moves the notes without a bump, for a version never released.
- `bun run release:check` checks that the files agree and that the bump is large enough. It needs
  the tags and full history: `git fetch --tags --unshallow` in a shallow clone.
- The Android versionCode is `major·1000000 + minor·1000 + patch`, so it always increases.

## Releases

1. On a branch, run `bun run version:auto`, commit, and open a pull request titled
   `chore(release): vX.Y.Z`.
2. Merge it. `release-tag.yml` tags the merge commit and calls `release.yml`, which builds and
   checks the signed APK and AAB and the desktop packages, and creates a **draft** release with checksums, a manifest and
   notes from the changelog.
3. Check the draft on GitHub and publish it.

Never push a release tag by hand. If tagging failed, fix the cause and run **Release tag** again on
`master` from the Actions page.

- **A build failed after the tag was made:** for a passing problem, use **Re-run failed jobs** on the
  same run. For a fault in the code, fix it and release the next patch version; the tag stays. Merge a
  release pull request only when CI is green.
- **Dry run:** start the **Release** workflow by hand, on any branch. It builds and checks
  everything but creates no release. Do this before merging a change to the build.
- **Debug APK:** every CI run has an `android-arm64-debug-apk` artifact, kept for 7 days.
- **Desktop packages:** every CI run has `release-windows-x64` and `release-linux-amd64` artifacts, kept
  for 7 days.
- **What fails a release:** a tag that does not match `VERSION`, a missing changelog section, a
  failed build, or an Android file that is unsigned or signed with a debug key.
- **The run summary lists the signing certificate.** It must stay the same: Android does not update
  an app signed with another key.

Two facts about earlier versions:

- The tag `v1.1.0` belongs to the starter project, not to Cuneva. It stays because the release
  checks count every tag, which is why the first Cuneva release is 1.2.0.
- 1.2.1 has a tag but no downloads, because its build failed. 1.2.2 replaced it.

### Signing secrets

Set these under **Settings › Secrets and variables › Actions**:

| Secrets | Needed for |
|---|---|
| `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` | A release. Without them only an unsigned dry run works |
| `ANDROID_DEBUG_KEYSTORE_BASE64` | Optional. Gives every CI debug APK the same key, so they update in place |

To create the release keystore and store it (keep the `.jks` file and passwords somewhere safe and
out of the repository; without them you can no longer update the app):

```bash
keytool -genkeypair -v -keystore release.jks -alias release -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 release.jks | gh secret set ANDROID_KEYSTORE_BASE64
gh secret set ANDROID_KEYSTORE_PASSWORD
gh secret set ANDROID_KEY_ALIAS --body release
gh secret set ANDROID_KEY_PASSWORD
```

The debug keystore must use Android's standard debug values (alias `androiddebugkey`,
passwords `android`):

```bash
keytool -genkeypair -v -keystore debug.keystore -alias androiddebugkey -storepass android -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
base64 -w0 debug.keystore | gh secret set ANDROID_DEBUG_KEYSTORE_BASE64
```

## Troubleshooting

- **The dev server does not reload in Docker:** start it with `-Ports`. Polling is switched on
  through `VITE_USE_POLLING`.
- **A version command refuses to run:** read the `FAIL` line. Usually `[Unreleased]` in
  `CHANGELOG.md` is empty, or the version files disagree.
- **A debug APK does not install over an older one:** it has another debug key. Uninstall the old
  one with `adb uninstall dev.vanam.cuneva.debug`.
- **The Android job fails with status code 429:** Maven Central limited the runner. Gradle already
  retried, so re-run the failed job.
- **Gradle's wrapper fails with "Connect timed out":** Java tries only one address, and some
  networks cannot reach it. Download `gradle-<version>-bin.zip` with curl, check its `.sha256`, and
  put it in `/root/.gradle/wrapper/dists/…/<hash>/` in the `gradle-cache` volume.
- **Changing the JDK:** update the `JDK_*` arguments in `docker/android.Dockerfile` and
  `JAVA_VERSION` in `android-build.yml` together. A test checks that they match.
- **`emulator:check` fails after a design change:** the output names the rule and element. For
  colours, the unit test "colour tokens meet WCAG AA" shows which pair fails.
