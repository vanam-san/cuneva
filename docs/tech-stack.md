# Technology stack

What Cuneva is built with, and why the less usual choices were made. Exact versions are in the
lockfiles (`bun.lock`, `website/bun.lock`, `src-tauri/Cargo.lock`), the Dockerfiles in `docker/` and
the workflows in `.github/workflows/`.

## App

| Part | Used for |
|---|---|
| Tauri 2 | The app around the interface, and the bridge to Rust |
| Vue 3, Vue Router, Pinia | Interface, pages and state |
| TypeScript (strict), Vite | Language and build |
| Tailwind CSS 4, shadcn-vue, reka-ui, Lucide | Styling, components and icons |
| ECharts, vue-echarts | Charts and their PNG export |
| @tanstack/vue-virtual | Drawing only the visible rows of a long transaction list |
| Tauri plugins: dialog, fs, persisted-scope, log, os, notification | File pickers, picked files, local log, device details, reminders |
| tauri-plugin-single-instance | One running copy on Windows and Linux |

## Rust core

| Crate | Used for |
|---|---|
| rusqlite (`bundled`) | SQLite, the same version on every device |
| argon2 | Checking the admin password, and turning the backup password into a key |
| x25519-dalek, hkdf, chacha20poly1305, zeroize | Encrypted backups |
| zip, flate2, sha2 | Backup files, their checksum, and Excel export |
| csv, quick-xml | Reading statements |
| uuid | Record IDs that stay unique across devices |
| calamine, tempfile | Tests only |

## Tools

| Tool | Used for |
|---|---|
| Bun | The only JavaScript runtime, package manager and script runner |
| Docker | Every build and check, so nothing is installed on the host |
| Vitest, Vue Test Utils, happy-dom | Frontend tests |
| ESLint, vue-tsc, rustfmt, clippy | Code checks |
| axe-core | Accessibility check on the Android emulator |
| Android SDK and NDK, Gradle, Temurin JDK | Android builds. Android 7 (API 24) is the oldest supported |
| cargo-xwin, NSIS | The Windows installer, also built from Linux |
| Astro Starlight, Mermaid | This website and its diagrams |

## Choices worth knowing

- **SQL stays in Rust.** `rusqlite` was chosen over `tauri-plugin-sql`, so the interface sends typed
  commands and never SQL.
- **No decimal library.** Amounts are whole minor units and rates are exact decimal text;
  `money.rs` converts with integers, and `src/lib/money.ts` does the same with `BigInt`.
- **No Excel library in the app.** The export writes the workbook itself and packs it with `zip`.
- **No date or translation library.** `Intl` formats dates and numbers, and the interface is
  English only.
- **TypeScript stays on 6.** `vue-tsc`, `typescript-eslint` and `astro check` do not support
  TypeScript 7 yet.
- **JDK 25,** the current long-term release. The Tauri CLI warns that newer ones are too new.
- **GitHub Actions are pinned to commit hashes,** with the version in a comment.
