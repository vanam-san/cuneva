# Releases

Sources: `git tag --list` (`v1.0.0`) and the repository's GitHub releases
(`gh release list`: v1.0.0, Latest).

| Version | Release date | Summary |
|---|---|---|
| [1.0.0](https://github.com/vanam-san/tauri-vue-starter/releases/tag/v1.0.0) | 2026-12-15 | First release: every showcase section, native integration (SQLite, file access, tray, notifications), desktop and Android packaging, release automation, accessibility and error handling. See `CHANGELOG.md` → `[1.0.0]`. |

## 1.0.0 (2026-12-15)

- **Tag:** `v1.0.0` on `f23f933` (`chore(release): prepare v1.0.0 and make changelog tests
  release-safe`, merged as PR #10).
- **Packages (all unsigned):** Windows x64 (NSIS `…_x64_unsigned-setup.exe`, MSI), macOS x64
  (DMG), Linux amd64 (AppImage, deb, rpm `x86_64`), Android arm64-v8a (APK, AAB), plus
  `SHA256SUMS.txt` and `release-manifest.json`.
- **Missing: macOS Apple Silicon (aarch64).** Its job in release run 49551905765 never got a
  runner and was cancelled, so the workflow's publish job was skipped. At the owner's request the
  release was published from the other four builds of that run: the artifacts were downloaded,
  passed the release name gate (`release:manifest --release --require` without `dmg:aarch64`),
  and their checksums and manifest were computed from the files (`sha256sum --check` OK for all
  8). It was created as a draft, checked (10 assets uploaded, sizes matching) and then published.
  The release notes say that Intel Macs can use the x64 DMG. This is the one release made outside
  the release workflow.
- **Release notes edited (2026-12-15):** the page first showed the whole `[1.0.0]` changelog
  section. At the owner's request it was replaced with a short summary, a Downloads table and
  known issues: the unsigned APK cannot be installed, there is no Apple Silicon build, and all
  packages are unsigned. Assets and tag are unchanged.

## 1.1.0 (pending)

- Release PR `chore(release): v1.1.0` from `chore/release-v1.1.0`. Merging it tags `v1.1.0` and
  runs the release workflow; this entry is completed once the draft is published.

Releases are produced by `.github/workflows/release.yml`. Merging a release PR that changes
`VERSION` runs `release-tag.yml`, which tags the merge commit and calls it; a pushed `vX.Y.Z` tag
also starts it. The workflow creates a draft GitHub release with versioned packages,
`SHA256SUMS.txt` and `release-manifest.json`. A maintainer then publishes it. See the
[development guide](development.md#releases).
