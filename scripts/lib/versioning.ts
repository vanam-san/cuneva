/**
 * Version rules shared by `bun run version:*` and `bun run release:check`.
 *
 * VERSION is the single source of truth. These pure functions read and rewrite the
 * other version files as text, so formatting and unrelated lines are left untouched.
 * They are unit-tested in src/__tests__/phase5.test.ts.
 */

export type BumpPart = 'patch' | 'minor' | 'major'

export interface Semver {
  major: number
  minor: number
  patch: number
}

/** Release versions are plain MAJOR.MINOR.PATCH (no pre-release or build suffix). */
const CORE = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/

export function parseSemver(version: string): Semver {
  const m = version.trim().match(CORE)
  if (!m) throw new Error(`"${version}" is not a MAJOR.MINOR.PATCH version`)
  return { major: Number(m[1]), minor: Number(m[2]), patch: Number(m[3]) }
}

export function formatSemver(v: Semver): string {
  return `${v.major}.${v.minor}.${v.patch}`
}

export function compareSemver(a: string, b: string): number {
  const x = parseSemver(a)
  const y = parseSemver(b)
  return x.major - y.major || x.minor - y.minor || x.patch - y.patch
}

export function bumpVersion(version: string, part: BumpPart): string {
  const v = parseSemver(version)
  if (part === 'major') return formatSemver({ major: v.major + 1, minor: 0, patch: 0 })
  if (part === 'minor') return formatSemver({ major: v.major, minor: v.minor + 1, patch: 0 })
  return formatSemver({ major: v.major, minor: v.minor, patch: v.patch + 1 })
}

/** Google Play's upper limit for versionCode. */
export const MAX_ANDROID_VERSION_CODE = 2_100_000_000

/**
 * The Android versionCode the Tauri CLI derives from the app version
 * (major·1 000 000 + minor·1 000 + patch). It rises with every semver bump as long as
 * minor and patch stay below 1000, which this function enforces.
 */
export function androidVersionCode(version: string): number {
  const v = parseSemver(version)
  if (v.minor > 999 || v.patch > 999) {
    throw new Error(`${version}: minor and patch must be below 1000 to keep the Android versionCode increasing`)
  }
  const code = v.major * 1_000_000 + v.minor * 1_000 + v.patch
  if (code < 1 || code > MAX_ANDROID_VERSION_CODE) {
    throw new Error(`${version}: Android versionCode ${code} is outside 1…${MAX_ANDROID_VERSION_CODE}`)
  }
  return code
}

/** `v1.2.3` → `1.2.3`; anything else is rejected. */
export function versionFromTag(tag: string): string {
  const m = tag.trim().match(/^v(\d+\.\d+\.\d+)$/)
  if (!m) throw new Error(`Tag "${tag}" is not of the form vMAJOR.MINOR.PATCH`)
  parseSemver(m[1]!)
  return m[1]!
}

/** Versions of all `vX.Y.Z` tags, ignoring other tags. */
export function releaseTagVersions(tags: Iterable<string>): string[] {
  const out: string[] = []
  for (const tag of tags) {
    try {
      out.push(versionFromTag(tag))
    } catch {
      // not a release tag
    }
  }
  return out.sort(compareSemver)
}

/**
 * A release must be newer than every other release tag, so its Android versionCode
 * is higher than any version already published. The tag of the version itself (when
 * releasing it) is ignored.
 */
export function checkNewerThanReleases(version: string, tagVersions: string[]): string | undefined {
  const older = tagVersions.filter((t) => t !== version)
  const latest = older.at(-1)
  if (latest && compareSemver(version, latest) <= 0) {
    return `${version} is not newer than the existing release v${latest} (Android versionCode ${androidVersionCode(version)} ≤ ${androidVersionCode(latest)})`
  }
  return undefined
}

// ---------------------------------------------------------------------------
// Bumps from Conventional Commits
// ---------------------------------------------------------------------------

/** How much a set of changes needs: nothing, or a patch, minor or major release. */
export type BumpLevel = 'none' | BumpPart

const LEVEL_ORDER: Record<BumpLevel, number> = { none: 0, patch: 1, minor: 2, major: 3 }

/** The larger of two bump levels. */
export function maxBump(a: BumpLevel, b: BumpLevel): BumpLevel {
  return LEVEL_ORDER[a] >= LEVEL_ORDER[b] ? a : b
}

/** Header `type(scope)!: description` of a Conventional Commit. */
const COMMIT_HEADER = /^(\w+)(?:\([^)]*\))?(!)?: \S/
/** Footer that marks a breaking change. */
const BREAKING_FOOTER = /^BREAKING[ -]CHANGE: \S/m

/**
 * The bump one commit message needs: a breaking change (`type!:` or a `BREAKING CHANGE:`
 * footer) → major, `feat` → minor, `fix` or `perf` → patch, anything else → none.
 */
export function commitBump(message: string): BumpLevel {
  const header = message.trimStart().split('\n', 1)[0] ?? ''
  const m = header.match(COMMIT_HEADER)
  if (!m) return 'none'
  if (m[2] === '!' || BREAKING_FOOTER.test(message)) return 'major'
  const type = m[1]!.toLowerCase()
  if (type === 'feat') return 'minor'
  if (type === 'fix' || type === 'perf') return 'patch'
  return 'none'
}

export interface RequiredBump {
  level: BumpLevel
  /** First line of every commit that needs a release, with the level it needs. */
  reasons: { header: string; level: BumpPart }[]
}

/** The bump a set of commits needs: the largest any single commit needs. */
export function requiredBump(messages: string[]): RequiredBump {
  let level: BumpLevel = 'none'
  const reasons: RequiredBump['reasons'] = []
  for (const message of messages) {
    const own = commitBump(message)
    if (own === 'none') continue
    level = maxBump(level, own)
    reasons.push({ header: message.trimStart().split('\n', 1)[0]!, level: own })
  }
  return { level, reasons }
}

/** Which part changed from one version to a newer one (none when equal). */
export function bumpBetween(from: string, to: string): BumpLevel {
  const a = parseSemver(from)
  const b = parseSemver(to)
  if (compareSemver(to, from) <= 0) return 'none'
  if (b.major !== a.major) return 'major'
  if (b.minor !== a.minor) return 'minor'
  return 'patch'
}

/**
 * The new version must be at least as large a bump over the previous release as its
 * commits need: a `feat` cannot ship as a patch, a breaking change not as a minor.
 * A larger bump than needed is allowed.
 */
export function checkBumpCoversCommits(previous: string, next: string, messages: string[]): string | undefined {
  const { level, reasons } = requiredBump(messages)
  const actual = bumpBetween(previous, next)
  if (LEVEL_ORDER[actual] >= LEVEL_ORDER[level]) return undefined
  const why = reasons.filter((r) => r.level === level).map((r) => `"${r.header}"`).join(', ')
  return `${previous} → ${next} is a ${actual} bump, but the commits since v${previous} need a ${level} bump (${why}); use bun run version:auto`
}

/** The newest release tag older than `version`, i.e. the release a new version follows. */
export function previousRelease(version: string, tagVersions: string[]): string | undefined {
  return tagVersions.filter((t) => compareSemver(t, version) < 0).sort(compareSemver).at(-1)
}

// ---------------------------------------------------------------------------
// Reading and rewriting the version files
// ---------------------------------------------------------------------------

/** Top-level `"version"` of a JSON file indented with two spaces (package.json, tauri.conf.json). */
const JSON_VERSION = /^( {2}"version":\s*")([^"]*)(")/m

export function readJsonVersion(text: string): string | undefined {
  return text.match(JSON_VERSION)?.[2]
}

export function setJsonVersion(text: string, version: string): string {
  if (!JSON_VERSION.test(text)) throw new Error('No top-level "version" field found')
  return text.replace(JSON_VERSION, `$1${version}$3`)
}

/** The `[package]` table of Cargo.toml: from its header to the next table header. */
function cargoPackageRange(text: string): [number, number] {
  const start = text.search(/^\[package\]\s*$/m)
  if (start === -1) throw new Error('Cargo.toml has no [package] table')
  const rest = text.slice(start + 1)
  const next = rest.search(/^\[/m)
  return [start, next === -1 ? text.length : start + 1 + next]
}

const TOML_VERSION = /^(version\s*=\s*")([^"]*)(")/m

export function readCargoTomlVersion(text: string): string | undefined {
  const [a, b] = cargoPackageRange(text)
  return text.slice(a, b).match(TOML_VERSION)?.[2]
}

export function setCargoTomlVersion(text: string, version: string): string {
  const [a, b] = cargoPackageRange(text)
  const table = text.slice(a, b)
  if (!TOML_VERSION.test(table)) throw new Error('Cargo.toml [package] has no version')
  return text.slice(0, a) + table.replace(TOML_VERSION, `$1${version}$3`) + text.slice(b)
}

function lockEntry(crate: string): RegExp {
  const name = crate.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "${name}"\\r?\\nversion = ")([^"]*)(")`, 'g')
}

export function readCargoLockVersion(text: string, crate: string): string | undefined {
  const matches = [...text.matchAll(lockEntry(crate))]
  return matches.length === 1 ? matches[0]![2] : undefined
}

/** Rewrites only the `version` line of the crate's own `[[package]]` entry. */
export function setCargoLockVersion(text: string, crate: string, version: string): string {
  const count = [...text.matchAll(lockEntry(crate))].length
  if (count !== 1) throw new Error(`Cargo.lock has ${count} entries for ${crate}; expected exactly 1`)
  return text.replace(lockEntry(crate), `$1${version}$3`)
}

// ---------------------------------------------------------------------------
// CHANGELOG (Keep a Changelog)
// ---------------------------------------------------------------------------

const escapeRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

/** Body of `## [version]` (or `## [Unreleased]`), up to the next `## ` heading, trimmed. */
export function changelogSection(text: string, version: string): string | undefined {
  const heading = new RegExp(`^## \\[${escapeRe(version)}\\][^\\n]*\\n`, 'm')
  const m = heading.exec(text)
  if (!m) return undefined
  const body = text.slice(m.index + m[0].length)
  const end = body.search(/^## /m)
  return (end === -1 ? body : body.slice(0, end)).trim()
}

/**
 * Turns the `[Unreleased]` notes into `## [version] - date` and starts a new, empty
 * `[Unreleased]` section above them. Refuses when the version already has a section
 * or when there are no unreleased notes to release.
 */
export function rollChangelog(text: string, version: string, date: string): string {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) throw new Error(`Date "${date}" is not YYYY-MM-DD`)
  if (changelogSection(text, version) !== undefined) throw new Error(`CHANGELOG.md already has a section for ${version}`)
  const unreleased = changelogSection(text, 'Unreleased')
  if (unreleased === undefined) throw new Error('CHANGELOG.md has no "## [Unreleased]" section')
  if (unreleased === '') throw new Error('CHANGELOG.md [Unreleased] is empty; add release notes first')
  return text.replace(/^## \[Unreleased\][^\n]*\n/m, `## [Unreleased]\n\n## [${version}] - ${date}\n`)
}
