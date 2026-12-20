# Releases

Sources: `git tag --list` (no local tags), `git ls-remote --tags origin` and the GitHub releases of
`vanam-san/cuneva` (none).

**Cuneva has no published releases yet.**

| Version | Date | Summary |
|---|---|---|
| 1.2.0 | Prepared 2026-12-20, not tagged yet | First Cuneva release, Android only (APK and AAB, arm64-v8a). Accounts and transactions with transfers and splits, statement import, envelope budget, rules, schedules with private alerts, reports with PNG, CSV and Excel export, multiple currencies, the admin password lock and portable backups that restore on any Android device. `VERSION` is 1.2.0 in the release PR `chore(release): v1.2.0`; the `v1.2.0` tag and the draft GitHub release are made when that PR merges. |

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
