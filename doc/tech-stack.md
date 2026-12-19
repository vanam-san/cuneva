# Technology stack and dependency inventory

Sources: `package.json`, `bun.lock`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`,
`docker/toolchain.Dockerfile`, `docker/android.Dockerfile`, `docker/windows-cross.Dockerfile`,
`src-tauri/gen/android/**/*.gradle.kts`,
`.bun-version`, `.github/workflows/*.yml`. Versions are those resolved in the lockfiles
unless stated otherwise.

Cuneva ships for Android only (2026-12-16). The Windows cross-compile toolchain and the desktop
CI runners below stay in the tree until Phase 8 removes them; they are not part of the product.

## Toolchain

| Tool | Version | Source / pinning |
|---|---|---|
| Bun | 1.4.5 | `.bun-version`, `packageManager`, `engines.bun >=1.4.5`, Docker base `oven/bun:1.4.5` |
| Rust / Cargo | 1.100.1 | `ARG RUST_TOOLCHAIN` in Dockerfile; crate `rust-version = "1.92"` (minimum) |
| Docker base OS | Debian 13 (trixie) | `oven/bun:1.4.5` image |
| WebKitGTK | 4.1 (Debian package) | Dockerfile apt packages, not version-pinned |
| shadcn-vue CLI | unpinned (`bunx --bun shadcn-vue@latest`) | used once to vendor components into `src/components/ui` |
| tauri-driver | 2.2.0 | `ARG TAURI_DRIVER_VERSION` in Dockerfile (`cargo install --locked`); used by `scripts/smoke-native.ts` |
| WebKitWebDriver (`webkit2gtk-driver`), Xvfb, xauth, D-Bus | Debian packages (webkit2gtk-driver 2.54.3 at image build) | Dockerfile apt packages, not version-pinned |

## Android toolchain (`docker/android.Dockerfile`, Compose profile `android`)

| Tool | Version | Source / pinning |
|---|---|---|
| JDK | Eclipse Temurin 25.0.5.1+2 (LTS) | `ARG JDK_RELEASE`/`JDK_URL`, verified by `JDK_SHA256`; same major as `JAVA_VERSION` in `release.yml` |
| Android SDK command-line tools | 24.0 (build 17093898) | `ARG CMDLINE_TOOLS_BUILD`, verified by the SHA-1 from Google's `repository2-3.xml` |
| SDK platform | `platforms;android-37.0` (Android 17) | `ARG ANDROID_PLATFORM`; `compileSdk`/`targetSdk` 37 |
| Build-tools | 37.0.0 | `ARG ANDROID_BUILD_TOOLS` |
| NDK | r30 (30.0.16248370, 2026 LTS) | `ARG ANDROID_NDK`; exported as `NDK_HOME` |
| Platform-tools | latest at image build (37.0.3) | `sdkmanager --install platform-tools`, not pinned |
| Rust Android targets | `aarch64-linux-android` (release), `x86_64-linux-android` (emulator) | `rustup target add` |
| Gradle (wrapper) | 9.9.2 | `src-tauri/gen/android/gradle/wrapper/gradle-wrapper.properties` (from the Tauri CLI 2.13.1 template) |
| Android Gradle Plugin / Kotlin Gradle plugin | 9.5.2 / 2.2.10 | `src-tauri/gen/android/build.gradle.kts`, `buildSrc/build.gradle.kts` |
| Android SDK levels | compileSdk 37, targetSdk 37, minSdk 24 | `src-tauri/gen/android/app/build.gradle.kts`; minSdk also in `tauri.conf.json` |
| AndroidX / Material (app) | webkit 1.14.0, appcompat 1.7.1, activity-ktx 1.10.1, lifecycle-process 2.10.0, material 1.12.0 | `app/build.gradle.kts` dependencies (template defaults) |
| Emulator (target `android-emulator`) | `emulator` latest stable + `system-images;android-37.0;google_apis;x86_64` | `ARG ANDROID_SYSTEM_IMAGE`; needs `/dev/kvm` |

## Windows cross-compile toolchain (`docker/windows-cross.Dockerfile`, Compose profile `windows`)

| Tool | Version | Source / pinning |
|---|---|---|
| NSIS (`makensis`) | 3.11 (Debian package, `v3.11-1Debian`) | apt, not version-pinned |
| clang / lld / llvm | 19.1.7 (Debian packages) | apt, not version-pinned |
| cargo-xwin | 0.19.2 | `ARG CARGO_XWIN_VERSION`, `cargo install --locked` |
| Rust target | `x86_64-pc-windows-msvc` | `rustup target add` |
| MSVC CRT + Windows SDK | downloaded by cargo-xwin on first build (Microsoft license) | cached in the `xwin-cache` volume, not pinned |

Produces only the NSIS installer; WiX (MSI) needs Windows.

## JavaScript runtime dependencies

| Package | Resolved | Purpose |
|---|---|---|
| vue | 3.5.47 | UI framework |
| vue-router | 5.7.1 | Routing |
| pinia | 4.1.0 | State management |
| @vueuse/core | 15.1.0 | Composition utilities |
| @tauri-apps/api | 2.13.0 | Tauri IPC, window and dpi APIs (and `mocks` in tests) |
| @tauri-apps/plugin-dialog | 2.9.0 | Open and save dialogs |
| @tauri-apps/plugin-fs | 2.8.0 | Read and write files the user picked in a dialog |
| @tauri-apps/plugin-os | 2.4.0 | Platform, OS version, arch, locale |
| @tauri-apps/plugin-log | 2.10.2 | Frontend → native log file |
| reka-ui | 2.12.0 | Headless primitives under shadcn-vue |
| class-variance-authority | 0.7.1 | Component variants |
| cn | 0.5.2 | Class merging (shadcn) |
| @lucide/vue | 1.91.0 | Icons |
| vue-sonner | 2.1.0 | Toasts |
| @tanstack/vue-virtual | 3.13.60 | Virtual transaction list (D14). Brings @tanstack/virtual-core 3.20.0 |
| @tauri-apps/plugin-notification | 2.8.1 | JS bindings for the notification plugin (Phase 6 alerts) |
| echarts | 6.1.0 | Charts (modules registered in `src/lib/echarts.ts`): the Reports page (pie, bar, line), PNG export |
| vue-echarts | 8.4.0 | Vue wrapper for ECharts |
| vee-validate, @vee-validate/zod | 4.15.1 | Form state and validation. Not used by the Phase 3 forms, which share their password rules with Rust (`services/access.ts`); still unused by any page |
| zod | 3.25.76 | Schemas. Held on v3 because `@vee-validate/zod` peers on `zod ^3.24` |
| @tanstack/vue-table | 8.21.3 | Data table, kept for the Phase 5 register. Pinned `~8.21`: v9 replaced the API and shadcn-vue examples target v8 |
| @internationalized/date | 3.12.4 | Date values for reka-ui calendars |

## JavaScript development dependencies

| Package | Resolved | Notes |
|---|---|---|
| vite | 8.4.2 | Dev server / bundler |
| @vitejs/plugin-vue | 6.1.1 | |
| typescript | 6.0.3 | Pinned `~6.0.0`: TS 7 lacks the JS API that vue-tsc and typescript-eslint (`<6.1.0`) need |
| vue-tsc | 3.4.1 | Type checking |
| @vue/tsconfig | 0.9.1 | |
| @types/bun | 1.4.5 | |
| tailwindcss / @tailwindcss/vite | 4.3.5 | Styling |
| tw-animate-css | 1.4.0 | Animations |
| @tauri-apps/cli | 2.13.1 | Tauri CLI |
| eslint | 10.17.0 | Lint |
| @eslint/js | 10.0.1 | |
| typescript-eslint | 8.75.0 | |
| eslint-plugin-vue | 10.13.0 | |
| vue-eslint-parser | 10.5.1 | |
| globals | 17.15.0 | |
| vitest | 5.1.2 | Unit tests |
| @vue/test-utils | 2.6.0 | |
| happy-dom | 21.0.4 | Test DOM |
| axe-core | 4.14.1 (exact) | Accessibility rules injected into the real webview by `bun run a11y:check` |


## Rust crates (direct)

| Crate | Resolved | Purpose |
|---|---|---|
| tauri | 2.13.1 | Application runtime; feature `tray-icon` |
| tauri-build | 2.8.1 | Build script (app manifest for command permissions) |
| tauri-plugin-log | 2.10.2 | Logging (stdout + app log directory) |
| rusqlite | 0.44.0 | SQLite access; feature `bundled` compiles SQLite in (libsqlite3-sys 0.41.0), also for Android |
| tauri-plugin-dialog | 2.9.0 | Dialogs (`Cargo.toml` requires `2.8.4`, lock resolves 2.9.0) |
| tauri-plugin-fs | 2.8.0 | File system (`Cargo.toml` requires `2.7.1`) |
| tauri-plugin-persisted-scope | 2.4.3 | Remembers dialog-granted fs scope across restarts |
| tauri-plugin-notification | 2.8.1 | Local schedule alerts (Phase 6) and immediate budget alerts (Phase 7); granted on Android only, 9 permissions. Its Android library adds POST_NOTIFICATIONS, RECEIVE_BOOT_COMPLETED and WAKE_LOCK to the merged manifest; no exact-alarm permission |
| tauri-plugin-os | 2.4.0 | OS information |
| serde | 1.0.230 | Serialization |
| serde_json | 1.0.157 | JSON |
| log | 0.4.35 | Logging facade |
| uuid | 1.29.3 | UUIDv7 row IDs (feature `v7`); already in the lock as a Tauri dependency, so no new package |
| argon2 | 0.5.3 | Admin password verifier (Argon2id, PHC strings); `default-features = false`, features `alloc`, `password-hash`. Brings password-hash 0.5.0, blake2 0.10.6, base64ct 1.8.3, subtle 2.6.1, rand_core 0.6.4 and their digest crates. Optimised (`opt-level = 3`) in debug builds too, with blake2 |
| getrandom | 0.3.4 | Random salt for the verifier; already in the lock through other crates |
| zip | 9.9.0 | `.cunevabak` files; `default-features = false`, feature `deflate-flate2` only (no other compression or encryption). Brings typed-path 0.13.0, constant_time_eq 0.6.2, zeroize 1.9.2 and zeroize_derive 1.5.0 |
| flate2 | 1.1.11 | Deflate for zip; feature `rust_backend` (miniz_oxide). Already in the lock; named directly because nothing else enables a backend on Android |
| sha2 | 0.11.3 | SHA-256 of the backup's data file, and HKDF's hash; already in the lock through other crates |
| x25519-dalek | 3.0.0 | Backup key pair and per-file key agreement; feature `static_secrets`. Brings curve25519-dalek 5.1.0, curve25519-dalek-derive 0.1.1, fiat-crypto 0.3.0 |
| hkdf | 0.13.0 | HKDF-SHA256 from the X25519 shared secret to the file key. Brings hmac 0.13.0 |
| chacha20poly1305 | 0.11.0 | XChaCha20-Poly1305 for encrypted backups; `default-features = false`, feature `alloc`. Brings aead 0.6.1, cipher 0.5.2, poly1305 0.9.1, universal-hash 0.6.1, inout 0.2.6, cmov 0.5.4, ctutils 0.4.9 (chacha20 0.10.2 was already in the lock) |
| zeroize | 1.9.2 | Wipes derived key bytes; already in the lock through zip |
| csv | 1.4.0 | Reading CSV bank statements (D13); `default-features` kept. Brings csv-core 0.1.13 and ryu 1.0.23 |
| quick-xml | 0.42.0 | Reading CAMT.053 XML statements; `default-features = false`. Already in the lock through Tauri, so it adds no package |
| calamine (dev) | 0.40.0 | Reads exported XLSX files back in tests only (D12). Brings atoi_simd, cfb, codepage, core_detect, debug_unsafe, encoding_rs, fast-float2, multiversion_no_op, simdutf8 and zopfli, none of them in the app build |
| tempfile (dev) | 3.27.0 | Temporary directories in Rust tests |

`Cargo.lock` holds 497 packages in total (453 before Phase 3; argon2 added 11; in Phase 4 zip added 5 and backup encryption 14; in Phase 5 csv added 3 and the dev-only calamine 11), including transitive dependencies (e.g. wry 0.58.2,
tao 0.38.0). Crate resolution respects `rust-version = "1.92"`; the npm plugin packages are kept
on the same major.minor as their crates, which the Tauri CLI checks.

## CI and release automation (`.github/workflows/`)

Every action is pinned to a full commit SHA; the version in the table is the release that SHA
points to.

| Action / tool | Version | Pinning / notes |
|---|---|---|
| `actions/checkout` | v7.0.1 | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `oven-sh/setup-bun` | v2.2.0 | `0c5077e51419868618aeaa5fe8019c62421857d6`; reads `.bun-version` |
| `dtolnay/rust-toolchain` | master at 2026-12-10 | `d915a31d3cb64096b97269d1c7dd6373c82e7d31`; toolchain `RUST_TOOLCHAIN: 1.100.1` (matches the Dockerfile) |
| `Swatinem/rust-cache` | v2.9.3 | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |
| `actions/setup-java` | v6.3.0 | `d1374f8ac74474200d16ef8ecee22c7ae7a51880`; Temurin `JAVA_VERSION: 25` (LTS; major only, latest patch) |
| `gradle/actions/setup-gradle` | v6.5.0 | `e8fca55a592a1b6a1217db26eec54c8faaf5aceb`; `cache-provider: basic` (GitHub Actions cache only); also validates the Gradle wrapper checksum |
| `actions/upload-artifact` / `download-artifact` | v7.0.2 / v8.0.2 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` / `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| Runners | `ubuntu-24.04`, `ubuntu-22.04` (Linux release builds), `windows-latest`, `macos-latest` | `-latest` labels float with GitHub's images |
| Android SDK in CI | `platforms;android-37.0`, build-tools 37.0.0, NDK 30.0.16248370 | installed with the runner's preinstalled `sdkmanager` in `android-build.yml`; same values as the Android Dockerfile |
| Gradle download retries | 8 attempts, 2000 ms initial back-off | Gradle internal system properties set in the runner's `~/.gradle/gradle.properties` (Gradle 9.9.2 retries HTTP 408 and 429; defaults 3 and 1000 ms) |
| `gh` CLI | runner-provided, unpinned | checks for an existing release and creates the draft |
| `git` | runner-provided, unpinned | `release-tag.yml` creates and pushes the `vX.Y.Z` tag; `version:auto` and `release:check` read tags and commit messages (checkouts use `fetch-depth: 0`) |

## SQL approach

`rusqlite` with Rust commands was chosen over `tauri-plugin-sql`: the frontend never sends SQL,
only typed commands with bound parameters, and the bundled SQLite builds for Android too.

Money and exchange rates use no decimal crate: `src-tauri/src/money.rs` keeps amounts as `i64`
minor units and rates as exact decimal text, and converts with `i128` arithmetic (rates are
limited to 18 significant digits and 12 decimal places, so the product always fits). The
frontend mirror (`src/lib/money.ts`) uses the built-in `BigInt`.

## Deliberately not used

- `date-fns`, `motion-v`, `vaul-vue` and `vue-i18n` were dropped to keep the template lean. `Intl`
  covers date and number formatting, CSS handles motion, and reka-ui provides the drawer.
- The interface is English only (PROJECT_SHEET §4). The `locale` setting has no settings page; it
  stays at its default until Phase 7 adds Indian number formatting.

## Build output notes

- After Phase 1, `dist/` is about 1.3 MB. The largest chunk is the app entry: 293 kB minified
  (103 kB gzip). No page imports ECharts yet, so it is not in the bundle until Phase 7.
- Phase 5 adds no runtime XLSX library: the export writes the workbook XML itself and packs it
  with the `zip` crate already used for backups (D12). The register page (with the virtual list)
  is a separate lazy chunk, `TransactionRegister`, about 83 kB minified (24 kB gzip); the app
  entry is 309 kB (108 kB gzip).
