/**
 * Release validation (`bun run release:check`).
 *
 * Always checks that VERSION is MAJOR.MINOR.PATCH, that package.json,
 * tauri.conf.json, Cargo.toml and Cargo.lock all carry it, and that it yields a
 * valid Android versionCode.
 *
 *   --tag vX.Y.Z  the tag must name VERSION (in CI: GITHUB_REF_NAME when GITHUB_REF_TYPE=tag)
 *   --release     also require a non-empty CHANGELOG section for VERSION and a version
 *                 newer than every other vX.Y.Z tag, so the Android versionCode increases
 *   --notes <file> write that CHANGELOG section to <file> (for the GitHub release body)
 *
 * When VERSION is newer than the last release tag (a release PR, or the release itself),
 * it also checks that the bump is at least what the Conventional Commits since that tag
 * need: breaking → major, feat → minor, fix/perf → patch. Without the tags or history
 * this is a warning, and in --release mode a failure.
 */
import { writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { gitCommitMessages, gitTags, readAllVersions, readText, readVersionFile } from './lib/version-sources.ts'
import {
  androidVersionCode,
  changelogSection,
  checkBumpCoversCommits,
  checkNewerThanReleases,
  parseSemver,
  previousRelease,
  releaseTagVersions,
  versionFromTag,
} from './lib/versioning.ts'

const root = fileURLToPath(new URL('..', import.meta.url))
const args = process.argv.slice(2)
const option = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined)
const release = args.includes('--release')
const tag = option('--tag') ?? (process.env.GITHUB_REF_TYPE === 'tag' ? process.env.GITHUB_REF_NAME : undefined)
const notesFile = option('--notes')

const problems: string[] = []
const ok = (message: string) => console.log(`ok   ${message}`)
const check = (problem: string | undefined, message: string) => (problem ? problems.push(problem) : ok(message))
const attempt = (fn: () => string): string | undefined => {
  try {
    ok(fn())
    return undefined
  } catch (e) {
    return (e as Error).message
  }
}

const expected = readVersionFile(root)
const semverProblem = attempt(() => (parseSemver(expected), `VERSION: ${expected}`))
if (semverProblem) problems.push(`VERSION: ${semverProblem}`)

for (const [path, found] of readAllVersions(root)) {
  check(found === expected ? undefined : `${path}: ${found ?? '(missing)'} does not match VERSION ${expected}`, `${path}: ${found}`)
}

if (!semverProblem) {
  const p = attempt(() => `Android versionCode: ${androidVersionCode(expected)} (versionName ${expected})`)
  if (p) problems.push(p)
}

if (tag !== undefined) {
  const p = attempt(() => {
    const tagVersion = versionFromTag(tag)
    if (tagVersion !== expected) throw new Error(`tag ${tag} does not match VERSION ${expected}`)
    return `tag ${tag} matches VERSION`
  })
  if (p) problems.push(p)
}

if (release && !semverProblem) {
  const section = changelogSection(readText(root, 'CHANGELOG.md'), expected)
  check(section ? undefined : `CHANGELOG.md has no non-empty "## [${expected}]" section`, `CHANGELOG.md has release notes for ${expected}`)
  if (section && notesFile) writeFileSync(notesFile, `${section}\n`)

  const tags = gitTags(root)
  if (tags === undefined) problems.push('git tags unavailable; cannot confirm this version is newer than earlier releases')
  else {
    const versions = releaseTagVersions(tags)
    check(checkNewerThanReleases(expected, versions), `newer than earlier releases (${versions.filter((v) => v !== expected).map((v) => `v${v}`).join(', ') || 'none'})`)
  }
}

if (!semverProblem) checkBump()

/** A pending release must bump at least as much as its commits need. */
function checkBump() {
  const unavailable = (why: string) => {
    if (release) problems.push(`${why}; cannot check the bump against the commits`)
    else console.warn(`warn ${why}; bump not checked against the commits`)
  }
  const tags = gitTags(root)
  if (tags === undefined) return unavailable('git tags unavailable')
  const versions = releaseTagVersions(tags)
  if (versions.includes(expected) && !release) {
    ok(`VERSION ${expected} is already released; no pending bump to check`)
    return
  }
  const previous = previousRelease(expected, versions)
  if (previous === undefined) {
    ok(`first release; no earlier tag to compare the bump with`)
    return
  }
  const messages = gitCommitMessages(root, `v${previous}`)
  if (messages === undefined) return unavailable(`commits since v${previous} unavailable (shallow clone?)`)
  check(checkBumpCoversCommits(previous, expected, messages), `bump v${previous} → ${expected} covers the ${messages.length} commit(s) since v${previous}`)
}

if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`)
  process.exit(1)
}
console.log(`Release check passed for ${expected}${tag ? ` (tag ${tag})` : ''}${release ? ' in release mode' : ''}.`)
