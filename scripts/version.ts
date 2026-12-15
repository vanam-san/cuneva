/**
 * Version management (`bun run version:show|patch|minor|major`).
 *
 *   show              print VERSION
 *   android-code      print the Android versionCode derived from VERSION
 *   patch|minor|major bump VERSION and synchronise package.json, tauri.conf.json,
 *                     Cargo.toml and Cargo.lock; move the CHANGELOG [Unreleased]
 *                     notes under the new version
 *   changelog         move the [Unreleased] notes under the current VERSION without
 *                     bumping (for a version that was never released, e.g. 1.0.0)
 *   auto              pick the bump from the Conventional Commits since the last release
 *                     tag (breaking → major, feat → minor, fix/perf → patch), then bump
 *
 * Options for bumps and changelog: --dry-run (print the plan, write nothing), --date YYYY-MM-DD
 * (changelog date, default today in UTC), --root <dir> (operate on another checkout).
 *
 * A bump refuses to run when the version files disagree, when the new version
 * already has a git tag or a changelog section, or when there are no unreleased
 * notes, so an existing release is never silently overwritten.
 */
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { gitCommitMessages, gitTags, readAllVersions, readText, readVersionFile, VERSION_SOURCES, writeText } from './lib/version-sources.ts'
import { androidVersionCode, bumpVersion, releaseTagVersions, requiredBump, rollChangelog, type BumpPart } from './lib/versioning.ts'

const args = process.argv.slice(2)
const option = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined)
const command = args.find((a, i) => !a.startsWith('--') && !['--date', '--root'].includes(args[i - 1] ?? '')) ?? 'show'
const root = resolve(option('--root') ?? fileURLToPath(new URL('..', import.meta.url)))
const dryRun = args.includes('--dry-run')

function fail(message: string): never {
  console.error(`FAIL ${message}`)
  process.exit(1)
}

const current = readVersionFile(root)

if (command === 'show') {
  console.log(current)
} else if (command === 'android-code') {
  console.log(androidVersionCode(current))
} else if (command === 'patch' || command === 'minor' || command === 'major') {
  bump(command)
} else if (command === 'changelog') {
  releaseCurrent()
} else if (command === 'auto') {
  autoBump()
} else {
  console.error(`Unknown command "${command}". Use: show | android-code | patch | minor | major | changelog | auto`)
  process.exit(1)
}

function checkTagFree(version: string) {
  const tags = gitTags(root)
  if (tags === undefined) console.warn('warn: git tags unavailable; cannot check for an existing release tag')
  else if (releaseTagVersions(tags).includes(version)) fail(`tag v${version} already exists; refusing to reuse a released version`)
}

function rolledChangelog(version: string): string {
  try {
    return rollChangelog(readText(root, 'CHANGELOG.md'), version, option('--date') ?? new Date().toISOString().slice(0, 10))
  } catch (e) {
    fail((e as Error).message)
  }
}

/** Moves the [Unreleased] notes under the current, not yet released VERSION (e.g. the first release). */
function releaseCurrent() {
  checkTagFree(current)
  const changelog = rolledChangelog(current)
  if (!dryRun) writeText(root, 'CHANGELOG.md', changelog)
  console.log(`${dryRun ? 'would update' : 'updated'} CHANGELOG.md: [Unreleased] notes moved under [${current}]`)
}

/** Bumps by what the Conventional Commits since the last release tag need. */
function autoBump() {
  const tags = gitTags(root)
  if (tags === undefined) fail('git tags unavailable; cannot find the last release')
  const latest = releaseTagVersions(tags).at(-1)
  if (latest === undefined) fail('no vX.Y.Z release tag yet; release the first version with bun run version:changelog')
  if (latest !== current) fail(`VERSION ${current} is not the last release v${latest}; a release is already prepared or the files are out of step`)

  const messages = gitCommitMessages(root, `v${latest}`)
  if (messages === undefined) fail(`cannot read the commits since v${latest} (a shallow clone needs: git fetch --tags --unshallow)`)
  const { level, reasons } = requiredBump(messages)
  console.log(`${messages.length} commit(s) since v${latest}:`)
  for (const r of reasons) console.log(`  ${r.level.padEnd(5)} ${r.header}`)
  if (level === 'none') {
    fail(`no feat, fix, perf or breaking commits since v${latest}, so no release is needed; use bun run version:patch to release anyway`)
  }
  bump(level)
}

function bump(part: BumpPart) {
  const mismatched = readAllVersions(root).filter(([, v]) => v !== current)
  for (const [path, v] of mismatched) console.error(`FAIL ${path}: ${v ?? '(missing)'} (VERSION is ${current})`)
  if (mismatched.length) fail('version files disagree; fix them (bun run release:check) before bumping')

  const next = bumpVersion(current, part)
  const code = androidVersionCode(next)

  checkTagFree(next)
  const changelog = rolledChangelog(next)

  const writes: [string, string][] = [['VERSION', `${next}\n`]]
  for (const source of VERSION_SOURCES) writes.push([source.path, source.write(readText(root, source.path), next)])
  writes.push(['CHANGELOG.md', changelog])

  console.log(`${current} → ${next} (${part}); Android versionCode ${androidVersionCode(current)} → ${code}`)
  for (const [path, text] of writes) {
    if (!dryRun) writeText(root, path, text)
    console.log(`${dryRun ? 'would update' : 'updated'} ${path}`)
  }
  if (dryRun) console.log('Dry run: nothing was written.')
  else console.log(`Next: review the diff, commit and open the release PR; merging it tags v${next} and starts the release.`)
}
