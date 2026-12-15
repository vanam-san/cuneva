/**
 * Writes the GitHub release notes (`bun run release:notes`): the CHANGELOG groups for
 * VERSION, a Downloads table built from release-manifest.json, and a link comparing the
 * tag with the previous release tag. See scripts/lib/release-notes.ts.
 *
 * Options:
 *   --manifest <file>  release manifest (default dist-artifacts/release-manifest.json)
 *   --tag vX.Y.Z       the release tag (default vVERSION)
 *   --repo owner/name  GitHub repository (default GITHUB_REPOSITORY)
 *   --out <file>       write the notes here; without it they are printed
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { ReleaseManifest } from './lib/release-manifest.ts'
import { buildReleaseNotes } from './lib/release-notes.ts'
import { gitTags, readText, readVersionFile } from './lib/version-sources.ts'
import { changelogSection, previousRelease, releaseTagVersions } from './lib/versioning.ts'

const root = fileURLToPath(new URL('..', import.meta.url))
const args = process.argv.slice(2)
const option = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined)
const fail = (message: string): never => {
  console.error(`FAIL ${message}`)
  process.exit(1)
}

const version = readVersionFile(root)
const tag = option('--tag') ?? `v${version}`
const repo = option('--repo') ?? process.env.GITHUB_REPOSITORY ?? fail('no --repo and no GITHUB_REPOSITORY')
const manifestPath = resolve(root, option('--manifest') ?? 'dist-artifacts/release-manifest.json')
const out = option('--out')

const section = changelogSection(readText(root, 'CHANGELOG.md'), version) ?? fail(`CHANGELOG.md has no "## [${version}]" section`)
const manifest: ReleaseManifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
if (manifest.version !== version) fail(`${manifestPath} is for ${manifest.version}, not VERSION ${version}`)

const tags = gitTags(root) ?? fail('git tags unavailable; cannot find the previous release')
const previous = previousRelease(version, releaseTagVersions(tags))

const notes = buildReleaseNotes({ section, artifacts: manifest.artifacts, repo, tag, previousTag: previous && `v${previous}` })
if (out) {
  writeFileSync(resolve(out), notes)
  console.log(`Release notes for ${tag} written to ${out}${previous ? ` (compared with v${previous})` : ' (first release)'}.`)
} else console.log(notes)
