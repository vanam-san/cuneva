# Releases

Sources: `git tag --list` (no tags) and the GitHub releases of `vanam-san/cuneva` (none).

**Cuneva has no releases yet.** The first planned release is `v1.0.0` at the end of Phase 9
(see [DEVELOPMENT_PHASES.md](../DEVELOPMENT_PHASES.md)). Version `0.1.0` in `VERSION` is a
pre-release development version and has not been tagged.

Cuneva started from [tauri-vue-starter](https://github.com/vanam-san/tauri-vue-starter) v1.1.0.
That project's releases (`v1.0.0`, `v1.1.0`) belong to the starter and are not Cuneva releases.

Releases are produced by `.github/workflows/release.yml`. Merging a release PR that changes
`VERSION` runs `release-tag.yml`, which tags the merge commit and calls it; a pushed `vX.Y.Z` tag
also starts it. The workflow creates a draft GitHub release with versioned packages,
`SHA256SUMS.txt` and `release-manifest.json`. A maintainer then publishes it. See the
[development guide](development.md#releases).
