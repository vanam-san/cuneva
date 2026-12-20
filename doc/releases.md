# Releases

Sources: `git ls-remote --tags origin` (`v1.1.0`, `v1.2.0`, `v1.2.1`) and the GitHub releases
of `vanam-san/cuneva` (one draft, `v1.2.0`), checked 2026-12-20.

**Cuneva has no published releases yet.**

| Version | Date | Summary |
|---|---|---|
| 1.2.2 | Tagged 2026-12-20 (`d304c5d`) | No app changes. Release builds skip Android's release-only lint check, whose download from Maven Central failed the 1.2.1 build. The first release with the 1.2.1 signing check. Android versionCode 1002002. The `v1.2.2` tag is in the local repository; whether its release build finished was not checked in this refresh. |
| 1.2.1 | Tagged 2026-12-20 (`e1811d6`); **no release** | No app changes. The release build fails if the APK or AAB is unsigned or signed with an Android debug key, verifies the AAB signature, and lists the signing certificate's SHA-256 in the run summary. Its release build failed (Maven Central returned HTTP 429 to a Gradle download), so it has no downloads; 1.2.2 replaces it. The tag stays. |
| 1.2.0 | Tagged 2026-12-20 (`a396661`); draft release, not published | First Cuneva release, Android only (APK and AAB, arm64-v8a, both signed). Accounts and transactions with transfers and splits, statement import, envelope budget, rules, schedules with private alerts, reports with PNG, CSV and Excel export, multiple currencies, the admin password lock and portable backups that restore on any Android device. |

Version `0.1.0` was the development version during Phases 0–8 and was never tagged.

Cuneva started from [tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter) v1.1.0.
That project's releases (`v1.0.0`, `v1.1.0`) belong to the starter and are not Cuneva releases.
**The GitHub repository still has the starter's tag `v1.1.0`** (on the import commit `59281df`). It is not a
Cuneva release, but `release:check` treats every `vX.Y.Z` tag as one, so a Cuneva version must be
newer than 1.1.0 while that tag exists. That is why the first Cuneva release is 1.2.0, not 1.0.0 (owner decision, 2026-12-20); the tag stays.

Releases are produced by `.github/workflows/release.yml`. Merging a release PR that changes
`VERSION` runs `release-tag.yml`, which tags the merge commit and calls it; a pushed `vX.Y.Z` tag
also starts it. The workflow creates a draft GitHub release with versioned packages,
`SHA256SUMS.txt` and `release-manifest.json`. A maintainer then publishes it. See the
[development guide](development.md#releases).
