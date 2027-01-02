import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, describe, expect, it } from 'vitest'
import { releaseBaseName, releaseFileName, type BundleName } from '../../scripts/lib/bundle-names'
import { buildManifest, missingRequirements, parseReleaseFileName, sha256SumsText } from '../../scripts/lib/release-manifest'
import { buildReleaseNotes, changeGroups, downloadsTable } from '../../scripts/lib/release-notes'
import {
  androidVersionCode,
  bumpBetween,
  bumpVersion,
  changelogSection,
  checkBumpCoversCommits,
  checkNewerThanReleases,
  commitBump,
  compareSemver,
  previousRelease,
  readCargoLockVersion,
  readCargoTomlVersion,
  readJsonVersion,
  releaseTagVersions,
  requiredBump,
  rollChangelog,
  setCargoLockVersion,
  setCargoTomlVersion,
  setJsonVersion,
  versionFromTag,
} from '../../scripts/lib/versioning'

const root = join(__dirname, '../..')
const read = (path: string) => readFileSync(join(root, path), 'utf8')
const BASE = 'Cuneva'
const PRODUCT = 'Cuneva'

describe('semantic version bumps', () => {
  it.each([
    ['1.0.0', 'patch', '1.0.1'],
    ['1.0.0', 'minor', '1.1.0'],
    ['1.0.0', 'major', '2.0.0'],
    ['1.2.3', 'minor', '1.3.0'],
    ['1.2.3', 'major', '2.0.0'],
    ['0.9.9', 'patch', '0.9.10'],
  ] as const)('%s + %s → %s', (from, part, to) => {
    expect(bumpVersion(from, part)).toBe(to)
  })

  it('rejects anything but MAJOR.MINOR.PATCH', () => {
    for (const bad of ['1.0', '1.0.0-beta.1', 'v1.0.0', '01.0.0', '1.0.0+build', '']) {
      expect(() => bumpVersion(bad, 'patch')).toThrow()
    }
  })

  it('compares versions numerically', () => {
    expect(compareSemver('1.10.0', '1.9.9')).toBeGreaterThan(0)
    expect(compareSemver('2.0.0', '10.0.0')).toBeLessThan(0)
    expect(compareSemver('1.0.0', '1.0.0')).toBe(0)
  })
})

describe('Android versionCode', () => {
  it('matches the Tauri CLI formula (1.0.0 → 1000000, as aapt2 reported in Phase 4)', () => {
    expect(androidVersionCode('1.0.0')).toBe(1_000_000)
    expect(androidVersionCode('1.2.3')).toBe(1_002_003)
    expect(androidVersionCode('0.0.1')).toBe(1)
  })

  it('always increases with patch, minor and major bumps', () => {
    let version = '1.0.0'
    for (const part of ['patch', 'patch', 'minor', 'patch', 'major', 'minor'] as const) {
      const next = bumpVersion(version, part)
      expect(androidVersionCode(next)).toBeGreaterThan(androidVersionCode(version))
      version = next
    }
  })

  it('refuses versions that would break monotonic or exceed the Play limit', () => {
    expect(() => androidVersionCode('1.1000.0')).toThrow(/below 1000/)
    expect(() => androidVersionCode('1.0.1000')).toThrow(/below 1000/)
    expect(() => androidVersionCode('2101.0.0')).toThrow(/outside/)
    expect(() => androidVersionCode('0.0.0')).toThrow(/outside/)
  })
})

describe('tags and earlier releases', () => {
  it('reads only vX.Y.Z tags', () => {
    expect(versionFromTag('v1.2.3')).toBe('1.2.3')
    for (const bad of ['1.2.3', 'v1.2', 'v1.2.3-rc.1', 'release-1.2.3']) expect(() => versionFromTag(bad)).toThrow()
    expect(releaseTagVersions(['v1.10.0', 'v1.2.0', 'nightly', 'v1.9.0'])).toEqual(['1.2.0', '1.9.0', '1.10.0'])
  })

  it('requires a release to be newer than every other release tag', () => {
    expect(checkNewerThanReleases('1.0.0', [])).toBeUndefined()
    expect(checkNewerThanReleases('1.1.0', ['1.0.0'])).toBeUndefined()
    expect(checkNewerThanReleases('1.1.0', ['1.0.0', '1.1.0'])).toBeUndefined() // its own tag
    expect(checkNewerThanReleases('1.0.1', ['1.0.0', '1.1.0'])).toMatch(/not newer than the existing release v1\.1\.0/)
  })
})

describe('bumps from Conventional Commits', () => {
  it.each([
    ['feat: add SVG export', 'minor'],
    ['feat(charts): add SVG export', 'minor'],
    ['fix: keep the legend inside its card', 'patch'],
    ['fix(dashboard): keep the legend inside its card', 'patch'],
    ['perf: cache the chart data', 'patch'],
    ['feat!: drop the old settings format', 'major'],
    ['fix(api)!: rename the command', 'major'],
    ['refactor: split the store\n\nBREAKING CHANGE: the store API changed', 'major'],
    ['feat: new API\n\nBREAKING-CHANGE: old one removed', 'major'],
    ['docs: update the README', 'none'],
    ['chore(deps): bump vite', 'none'],
    ['ci: cache Gradle', 'none'],
    ['test: cover the gate', 'none'],
    ['build(android): use JDK 25', 'none'],
    ['Merge pull request #10 from owner/branch', 'none'],
    ['feature: not a conventional type', 'none'],
    ['feat:missing space', 'none'],
  ] as const)('%j → %s', (message, level) => {
    expect(commitBump(message)).toBe(level)
  })

  it('needs the largest bump of all commits and lists the reasons', () => {
    expect(requiredBump([]).level).toBe('none')
    expect(requiredBump(['docs: a', 'chore: b']).level).toBe('none')
    expect(requiredBump(['fix: a', 'docs: b']).level).toBe('patch')
    expect(requiredBump(['fix: a', 'feat: b', 'fix: c']).level).toBe('minor')
    const r = requiredBump(['feat: b', 'fix!: c', 'docs: d'])
    expect(r.level).toBe('major')
    expect(r.reasons).toEqual([
      { header: 'feat: b', level: 'minor' },
      { header: 'fix!: c', level: 'major' },
    ])
  })

  it('names the part that changed between two versions', () => {
    expect(bumpBetween('1.0.0', '1.0.1')).toBe('patch')
    expect(bumpBetween('1.0.3', '1.1.0')).toBe('minor')
    expect(bumpBetween('1.4.2', '2.0.0')).toBe('major')
    expect(bumpBetween('1.0.0', '1.0.0')).toBe('none')
    expect(bumpBetween('1.1.0', '1.0.9')).toBe('none')
  })

  it('refuses a bump smaller than the commits need and allows a larger one', () => {
    expect(checkBumpCoversCommits('1.0.0', '1.0.1', ['fix: a'])).toBeUndefined()
    expect(checkBumpCoversCommits('1.0.0', '1.1.0', ['fix: a', 'feat: b'])).toBeUndefined()
    expect(checkBumpCoversCommits('1.0.0', '2.0.0', ['feat!: c'])).toBeUndefined()
    expect(checkBumpCoversCommits('1.0.0', '1.1.0', ['fix: a'])).toBeUndefined() // larger is fine
    expect(checkBumpCoversCommits('1.0.0', '1.0.1', ['docs: only'])).toBeUndefined()
    expect(checkBumpCoversCommits('1.0.0', '1.0.1', ['feat: b'])).toMatch(/patch bump, but .* need a minor bump \("feat: b"\)/)
    expect(checkBumpCoversCommits('1.0.0', '1.1.0', ['feat: b', 'fix!: c'])).toMatch(/minor bump, but .* need a major bump \("fix!: c"\)/)
  })

  it('finds the release a new version follows', () => {
    expect(previousRelease('1.0.0', [])).toBeUndefined()
    expect(previousRelease('1.0.0', ['1.0.0'])).toBeUndefined()
    expect(previousRelease('1.1.0', ['1.0.0', '1.0.1'])).toBe('1.0.1')
    expect(previousRelease('1.1.0', ['1.0.0', '1.1.0', '1.0.1'])).toBe('1.0.1') // ignores its own tag
  })
})

describe('version file rewrites', () => {
  const pkg = '{\n  "name": "x",\n  "version": "1.0.0",\n  "engines": {\n    "version": "keep"\n  }\n}\n'
  const cargo = '[package]\nname = "cuneva"\nversion = "1.0.0"\n\n[dependencies]\nserde = { version = "1.0" }\nfoo = "1"\n'
  const lock =
    '[[package]]\nname = "serde"\nversion = "1.0.0"\n\n[[package]]\nname = "cuneva"\nversion = "1.0.0"\ndependencies = [\n "serde",\n]\n\n[[package]]\nname = "cuneva-extra"\nversion = "1.0.0"\n'

  it('changes only the top-level JSON version', () => {
    const out = setJsonVersion(pkg, '1.0.1')
    expect(readJsonVersion(out)).toBe('1.0.1')
    expect(out).toContain('"version": "keep"')
    expect(out.replace('1.0.1', '1.0.0')).toBe(pkg)
  })

  it('changes only the [package] version in Cargo.toml', () => {
    const out = setCargoTomlVersion(cargo, '2.0.0')
    expect(readCargoTomlVersion(out)).toBe('2.0.0')
    expect(out).toContain('serde = { version = "1.0" }')
    expect(out.replace('2.0.0', '1.0.0')).toBe(cargo)
  })

  it("changes only the crate's own Cargo.lock entry", () => {
    const out = setCargoLockVersion(lock, 'cuneva', '1.1.0')
    expect(readCargoLockVersion(out, 'cuneva')).toBe('1.1.0')
    expect(readCargoLockVersion(out, 'serde')).toBe('1.0.0')
    expect(readCargoLockVersion(out, 'cuneva-extra')).toBe('1.0.0')
    expect(() => setCargoLockVersion(lock, 'missing-crate', '1.1.0')).toThrow(/0 entries/)
  })

  it('reads the real repository files', () => {
    const version = read('VERSION').trim()
    expect(readJsonVersion(read('package.json'))).toBe(version)
    expect(readJsonVersion(read('src-tauri/tauri.conf.json'))).toBe(version)
    expect(readCargoTomlVersion(read('src-tauri/Cargo.toml'))).toBe(version)
    expect(readCargoLockVersion(read('src-tauri/Cargo.lock'), 'cuneva')).toBe(version)
  })
})

describe('CHANGELOG rollover', () => {
  const log = '# Changelog\n\nIntro.\n\n## [Unreleased]\n\n### Added\n\n- A thing.\n\n## [1.0.0] - 2026-01-01\n\n- First.\n'

  it('moves the unreleased notes under the new version', () => {
    const out = rollChangelog(log, '1.1.0', '2026-12-15')
    expect(out).toContain('## [Unreleased]\n\n## [1.1.0] - 2026-12-15\n\n### Added\n\n- A thing.')
    expect(changelogSection(out, 'Unreleased')).toBe('')
    expect(changelogSection(out, '1.1.0')).toBe('### Added\n\n- A thing.')
    expect(changelogSection(out, '1.0.0')).toBe('- First.')
  })

  it('refuses an existing version, empty notes and bad dates', () => {
    expect(() => rollChangelog(log, '1.0.0', '2026-12-15')).toThrow(/already has a section/)
    const empty = rollChangelog(log, '1.1.0', '2026-12-15')
    expect(() => rollChangelog(empty, '1.2.0', '2026-12-15')).toThrow(/empty/)
    expect(() => rollChangelog(log, '1.1.0', '15/12/2026')).toThrow(/YYYY-MM-DD/)
    expect(() => rollChangelog('# Changelog\n', '1.1.0', '2026-12-15')).toThrow(/no "## \[Unreleased\]"/)
  })

  it('has a real changelog with an [Unreleased] section and notes to release or released', () => {
    // Before a release the [Unreleased] notes are non-empty; right after one they are empty and
    // the current VERSION has its own non-empty section. Either way, there is something to ship.
    const log = read('CHANGELOG.md')
    const unreleased = changelogSection(log, 'Unreleased')
    expect(unreleased).toBeDefined()
    expect(Boolean(unreleased) || Boolean(changelogSection(log, read('VERSION').trim()))).toBe(true)
  })
})

describe('release file name gate', () => {
  it.each([
    ['Cuneva_1.0.0_arm64-v8a.apk', 'android', 'apk', 'arm64-v8a', true],
    ['Cuneva_1.0.0_arm64-v8a.aab', 'android', 'aab', 'arm64-v8a', true],
    ['Cuneva_1.0.0_arm64-v8a_unsigned.aab', 'android', 'aab', 'arm64-v8a', false],
    ['Cuneva_1.0.0_universal_unsigned.apk', 'android', 'apk', 'universal', false],
    ['Cuneva_1.0.0_x64_unsigned-setup.exe', 'windows', 'nsis', 'x64', false],
    ['Cuneva_1.0.0_amd64_unsigned.AppImage', 'linux', 'appimage', 'amd64', false],
    ['Cuneva_1.0.0_amd64_unsigned.deb', 'linux', 'deb', 'amd64', false],
    ['Cuneva_1.0.0_x86_64_unsigned.rpm', 'linux', 'rpm', 'x86_64', false],
  ])('accepts %s', (name, platform, format, architecture, signed) => {
    expect(parseReleaseFileName(name, BASE, '1.0.0')).toMatchObject({ platform, format, architecture, signed, debug: false })
  })

  it('marks debug builds', () => {
    expect(parseReleaseFileName('Cuneva_1.0.0_x86_64_debug.apk', BASE, '1.0.0')).toMatchObject({ debug: true, signed: false })
  })

  it.each([
    ['app-universal-release.apk', /must start with/],
    ['Cuneva 1.0.0_arm64-v8a.apk', /must start with/], // raw name with a space
    ['Cuneva_arm64-v8a.apk', /must start with/],
    ['Cuneva_1.0.1_arm64-v8a.apk', /must start with/],
    ['Cuneva_v1.0.0_arm64-v8a.apk', /must start with/],
    ['Cuneva_1.0.0_x64.apk', /not a apk architecture/],
    ['Cuneva_1.0.0_amd64.aab', /not a aab architecture/],
    ['Cuneva_1.0.0_arm64-v8a_signed.apk', /unexpected qualifier/],
    ['Cuneva_1.0.0_x64.zip', /not a release package type/],
    ['Cuneva_1.0.0_arm64-v8a.apk.idsig', /not a release package type/],
    ['Cuneva_1.0.0_x64.exe', /not a release package type/],
    ['Cuneva_1.0.0_x86_64.deb', /not a deb architecture/],
    // macOS is out of scope (D31).
    ['Cuneva_1.0.0_aarch64.dmg', /not a release package type/],
  ])('rejects %s', (name, reason) => {
    expect(() => parseReleaseFileName(name, BASE, '1.0.0')).toThrow(reason)
  })

  it('accepts every name bundles:collect can produce, all containing the version', () => {
    const bundles: BundleName[] = [
      { kind: 'apk', version: '1.2.3', arch: 'arm64-v8a' },
      { kind: 'aab', version: '1.2.3', arch: 'arm64-v8a' },
      { kind: 'apk', version: '1.2.3', arch: 'x86_64' },
      { kind: 'aab', version: '1.2.3', arch: 'universal' },
      { kind: 'nsis', version: '1.2.3', arch: 'x64' },
      { kind: 'appimage', version: '1.2.3', arch: 'amd64' },
      { kind: 'deb', version: '1.2.3', arch: 'amd64' },
      { kind: 'rpm', version: '1.2.3', arch: 'x86_64' },
    ]
    for (const bundle of bundles) {
      for (const extra of [undefined, 'unsigned', 'debug', 'unsigned_debug']) {
        const variant = [bundle.variant, extra].filter(Boolean).join('_') || undefined
        const name = releaseFileName(releaseBaseName(PRODUCT), { ...bundle, variant })
        expect(name).toContain('_1.2.3_')
        expect(() => parseReleaseFileName(name, BASE, '1.2.3')).not.toThrow()
      }
    }
  })
})

describe('checksums and manifest', () => {
  const hash = (s: string) => createHash('sha256').update(s).digest('hex')
  const files = ['Cuneva_1.0.0_arm64-v8a_unsigned.aab', 'Cuneva_1.0.0_arm64-v8a.apk'].map((name, i) => ({
    parsed: parseReleaseFileName(name, BASE, '1.0.0'),
    size: 10 + i,
    sha256: hash(name),
  }))

  it('builds a sorted manifest from real hashes', () => {
    const m = buildManifest({ application: PRODUCT, version: '1.0.0', tag: 'v1.0.0', releaseDate: '2026-12-15T00:00:00.000Z', files })
    expect(m).toMatchObject({ application: PRODUCT, version: '1.0.0', tag: 'v1.0.0' })
    expect(m.artifacts.map((a) => a.filename)).toEqual([
      // Sorted with localeCompare, which puts _ before .
      'Cuneva_1.0.0_arm64-v8a_unsigned.aab',
      'Cuneva_1.0.0_arm64-v8a.apk',
    ])
    expect(m.artifacts[0]).toMatchObject({ platform: 'android', architecture: 'arm64-v8a', format: 'aab', signed: false, size: 10 })
    expect(sha256SumsText(m.artifacts)).toBe(
      `${hash('Cuneva_1.0.0_arm64-v8a_unsigned.aab')}  Cuneva_1.0.0_arm64-v8a_unsigned.aab\n` +
        `${hash('Cuneva_1.0.0_arm64-v8a.apk')}  Cuneva_1.0.0_arm64-v8a.apk\n`,
    )
  })

  it('refuses invented checksums', () => {
    const fake = [{ ...files[0]!, sha256: 'abc123' }]
    expect(() => buildManifest({ application: PRODUCT, version: '1.0.0', releaseDate: 'x', files: fake })).toThrow(/invalid SHA-256/)
  })

  it('reports missing required outputs', () => {
    const artifacts = files.map((f) => ({ format: f.parsed.format, architecture: f.parsed.architecture }))
    expect(missingRequirements(artifacts, ['apk:arm64-v8a', 'aab:arm64-v8a', 'aab:x86_64', 'apk:universal'])).toEqual(['aab:x86_64', 'apk:universal'])
  })
})

// The scripts run under Bun; these end-to-end checks are skipped if tests run elsewhere.
const runScripts = !!process.versions.bun
const temps: string[] = []
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true })
})

/**
 * A scratch copy holding just the files the version and manifest scripts read. CHANGELOG.md is
 * a fixture with unreleased notes and no released sections, so these tests do not depend on
 * where the real changelog is in the release cycle.
 */
function scratchRepo(): string {
  const dir = mkdtempSync(join(tmpdir(), 'cuneva-phase5-'))
  temps.push(dir)
  for (const path of ['VERSION', 'package.json', 'scripts', 'src-tauri/tauri.conf.json', 'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock']) {
    cpSync(join(root, path), join(dir, path), { recursive: true })
  }
  writeFileSync(join(dir, 'CHANGELOG.md'), '# Changelog\n\n## [Unreleased]\n\n### Added\n\n- A scratch change.\n')
  return dir
}
const bun = (cwd: string, ...args: string[]) => spawnSync(process.execPath, args, { cwd, encoding: 'utf8' })

describe.runIf(runScripts)('scripts end to end', () => {
  it('version:patch synchronises every file on a scratch copy and refuses a repeat', () => {
    const dir = scratchRepo()
    const before = read('VERSION').trim()
    const next = bumpVersion(before, 'patch')

    const dry = bun(dir, 'scripts/version.ts', 'patch', '--dry-run', '--root', dir)
    expect(dry.status, dry.stderr).toBe(0)
    expect(readFileSync(join(dir, 'VERSION'), 'utf8').trim()).toBe(before)

    const run = bun(dir, 'scripts/version.ts', 'patch', '--root', dir, '--date', '2026-12-15')
    expect(run.status, run.stderr).toBe(0)
    const r = (p: string) => readFileSync(join(dir, p), 'utf8')
    expect(r('VERSION').trim()).toBe(next)
    expect(readJsonVersion(r('package.json'))).toBe(next)
    expect(readJsonVersion(r('src-tauri/tauri.conf.json'))).toBe(next)
    expect(readCargoTomlVersion(r('src-tauri/Cargo.toml'))).toBe(next)
    expect(readCargoLockVersion(r('src-tauri/Cargo.lock'), 'cuneva')).toBe(next)
    expect(r('CHANGELOG.md')).toContain(`## [Unreleased]\n\n## [${next}] - 2026-12-15\n`)

    // The [Unreleased] section is now empty, so a second bump is refused and writes nothing.
    const again = bun(dir, 'scripts/version.ts', 'patch', '--root', dir)
    expect(again.status).toBe(1)
    expect(again.stderr).toMatch(/empty/)
    expect(r('VERSION').trim()).toBe(next)
  })

  it('version:changelog releases the current version once, without bumping', () => {
    const dir = scratchRepo()
    const version = read('VERSION').trim()
    const run = bun(dir, 'scripts/version.ts', 'changelog', '--root', dir, '--date', '2026-12-15')
    expect(run.status, run.stderr).toBe(0)
    const log = readFileSync(join(dir, 'CHANGELOG.md'), 'utf8')
    expect(log).toContain(`## [Unreleased]\n\n## [${version}] - 2026-12-15\n`)
    expect(readFileSync(join(dir, 'VERSION'), 'utf8').trim()).toBe(version)
    expect(bun(dir, 'scripts/version.ts', 'changelog', '--root', dir).status).toBe(1)
  })

  /** Turns a scratch copy into a git repository whose current VERSION is released as a tag. */
  function scratchGit(dir: string, version: string) {
    const git = (...a: string[]) => {
      const r = spawnSync('git', ['-c', 'user.name=Test', '-c', 'user.email=test@example.invalid', ...a], { cwd: dir, encoding: 'utf8' })
      expect(r.status, r.stderr).toBe(0)
    }
    git('init', '-q')
    git('add', '-A')
    git('commit', '-q', '-m', 'chore: initial commit')
    git('tag', `v${version}`)
    return (message: string) => git('commit', '-q', '--allow-empty', '-m', message)
  }

  it('version:auto picks the bump from the commits since the last release tag', () => {
    const version = read('VERSION').trim()
    const cases: [string[], string][] = [
      [['fix: a', 'docs: b'], bumpVersion(version, 'patch')],
      [['fix: a', 'feat(x): b'], bumpVersion(version, 'minor')],
      [['feat: a', 'refactor: b\n\nBREAKING CHANGE: c'], bumpVersion(version, 'major')],
    ]
    for (const [messages, expected] of cases) {
      const dir = scratchRepo()
      const commit = scratchGit(dir, version)
      for (const m of messages) commit(m)
      const run = bun(dir, 'scripts/version.ts', 'auto', '--root', dir, '--date', '2026-12-15')
      expect(run.status, run.stderr).toBe(0)
      expect(readFileSync(join(dir, 'VERSION'), 'utf8').trim()).toBe(expected)
      // release:check reads the scratch copy's own tags and commits and accepts the bump.
      const check = bun(dir, 'scripts/release-check.ts', '--release', '--tag', `v${expected}`)
      expect(check.status, check.stderr + check.stdout).toBe(0)
      expect(check.stdout).toMatch(/ok {3}bump v.* covers the/)
    }
  })

  it('version:auto refuses when no commit needs a release', () => {
    const dir = scratchRepo()
    const version = read('VERSION').trim()
    const commit = scratchGit(dir, version)
    commit('docs: only docs')
    const run = bun(dir, 'scripts/version.ts', 'auto', '--root', dir)
    expect(run.status).toBe(1)
    expect(run.stderr).toMatch(/no release is needed/)
    expect(readFileSync(join(dir, 'VERSION'), 'utf8').trim()).toBe(version)
  })

  it('release:check fails a release PR whose bump is smaller than its commits need', () => {
    const dir = scratchRepo()
    const version = read('VERSION').trim()
    const commit = scratchGit(dir, version)
    commit('feat: a new page')
    expect(bun(dir, 'scripts/version.ts', 'patch', '--root', dir).status).toBe(0)
    const check = bun(dir, 'scripts/release-check.ts')
    expect(check.status).toBe(1)
    expect(check.stderr).toMatch(/patch bump, but the commits since v.* need a minor bump \("feat: a new page"\)/)
  })

  it('version bump refuses out-of-sync files', () => {
    const dir = scratchRepo()
    writeFileSync(join(dir, 'src-tauri/Cargo.toml'), setCargoTomlVersion(read('src-tauri/Cargo.toml'), '9.9.9'))
    const run = bun(dir, 'scripts/version.ts', 'minor', '--root', dir)
    expect(run.status).toBe(1)
    expect(run.stderr).toMatch(/Cargo\.toml: 9\.9\.9/)
  })

  it('release:manifest gates names and writes checksums from the real files', () => {
    const dir = scratchRepo()
    const version = read('VERSION').trim()
    const out = join(dir, 'dist-artifacts')
    mkdirSync(out)
    const apk = `${BASE}_${version}_arm64-v8a_unsigned.apk`
    writeFileSync(join(out, apk), 'not really an apk')

    const check = bun(dir, 'scripts/release-manifest.ts', '--check', '--release', '--require', 'apk:arm64-v8a')
    expect(check.status, check.stderr).toBe(0)
    expect(existsSync(join(out, 'SHA256SUMS.txt'))).toBe(false)

    const missing = bun(dir, 'scripts/release-manifest.ts', '--check', '--require', 'aab:arm64-v8a')
    expect(missing.status).toBe(1)
    expect(missing.stderr).toMatch(/required output missing: aab:arm64-v8a/)

    const run = bun(dir, 'scripts/release-manifest.ts', '--tag', `v${version}`, '--date', '2026-12-15T00:00:00.000Z')
    expect(run.status, run.stderr).toBe(0)
    const sha = createHash('sha256').update('not really an apk').digest('hex')
    expect(readFileSync(join(out, 'SHA256SUMS.txt'), 'utf8')).toBe(`${sha}  ${apk}\n`)
    const manifest = JSON.parse(readFileSync(join(out, 'release-manifest.json'), 'utf8'))
    expect(manifest).toMatchObject({ application: PRODUCT, version, tag: `v${version}` })
    expect(manifest.artifacts).toEqual([
      { platform: 'android', architecture: 'arm64-v8a', format: 'apk', filename: apk, size: 17, sha256: sha, signed: false, debug: false },
    ])

    // Never overwrites, and a generic file name fails the gate.
    expect(bun(dir, 'scripts/release-manifest.ts').status).toBe(1)
    rmSync(join(out, 'SHA256SUMS.txt'))
    rmSync(join(out, 'release-manifest.json'))
    writeFileSync(join(out, 'app-release.apk'), 'x')
    const generic = bun(dir, 'scripts/release-manifest.ts', '--check')
    expect(generic.status).toBe(1)
    expect(generic.stderr).toMatch(/app-release\.apk: name must start with/)
  })
})

describe('workflows', () => {
  const ci = read('.github/workflows/ci.yml')
  const release = read('.github/workflows/release.yml')
  const android = read('.github/workflows/android-build.yml')
  const desktop = read('.github/workflows/desktop-build.yml')
  const both = ci + release + android + desktop

  it('use Bun only, with the pinned version and a frozen lockfile', () => {
    expect(both).not.toMatch(/\b(npm|npx|pnpm|yarn)\b|setup-node/)
    expect(ci.match(/bun-version-file: \.bun-version/g)?.length).toBe(2)
    expect(release.match(/bun-version-file: \.bun-version/g)?.length).toBe(2)
    expect(android.match(/bun-version-file: \.bun-version/g)?.length).toBe(1)
    expect(desktop.match(/bun-version-file: \.bun-version/g)?.length).toBe(1)
    expect(both).not.toMatch(/bun install(?! --frozen-lockfile)/)
  })

  it('have no pipes that pipefail turns into spurious failures', () => {
    // Workflow steps run with `bash -e -o pipefail`. A reader that stops early (head,
    // grep -q) or a writer that never stops (yes) fails the step on a broken pipe even
    // when the real command succeeded. Release dry run 49439819901 failed this way.
    const lines = both.split('\n').map((l) => l.trim()).filter((l) => !l.startsWith('#'))
    expect(lines.filter((l) => /\|\s*head\b/.test(l))).toEqual([])
    expect(lines.filter((l) => /\|\s*grep\s+(-\w*q|--quiet)/.test(l))).toEqual([])
    expect(lines.filter((l) => /(^|[;&(]\s*)yes\s*\|/.test(l))).toEqual([])
    expect(android).toContain('{ yes || true; } | "$sdkmanager" --licenses')
  })

  it('pin every action to a full commit SHA', () => {
    const uses = [...both.matchAll(/uses:\s*(\S+)/g)].map((m) => m[1]!)
    expect(uses.length).toBeGreaterThan(10)
    // Third-party actions by SHA (owner/repo[/path]@sha); the shared workflow by local path.
    for (const u of uses) expect(u).toMatch(/^([\w.-]+\/[\w.-]+(\/[\w.-]+)*@[0-9a-f]{40}|\.\/\.github\/workflows\/(android|desktop)-build\.yml)$/)
  })

  it('run every quality gate in CI', () => {
    for (const cmd of ['bun run lint', 'bun run typecheck', 'bun run test', 'bun run build', 'cargo fmt', 'cargo clippy', '-D warnings', 'cargo test']) {
      expect(ci).toContain(cmd)
    }
    // The Windows and Linux packages are built as they are for a release (D31).
    expect(ci).toContain('uses: ./.github/workflows/desktop-build.yml')
  })

  it('keep the Rust toolchain in step with the Docker image', () => {
    const docker = read('docker/toolchain.Dockerfile').match(/RUST_TOOLCHAIN=(\S+)/)![1]
    expect(ci).toContain(`RUST_TOOLCHAIN: ${docker}`)
    expect(release).toContain(`RUST_TOOLCHAIN: ${docker}`)
    expect(android).toContain(`RUST_TOOLCHAIN: ${docker}`)
    expect(desktop).toContain(`RUST_TOOLCHAIN: ${docker}`)
  })

  it('build Android with the same LTS JDK major as the Docker image', () => {
    const jdk = read('docker/android.Dockerfile').match(/JDK_RELEASE=(\d+)\./)![1]
    expect(jdk).toBe('25')
    expect(android).toMatch(new RegExp(`JAVA_VERSION: '${jdk}'`))
  })

  it('validate the tag, refuse existing releases and only create drafts', () => {
    expect(release).toMatch(/tags: \['v\*\.\*\.\*'\]/)
    expect(release).toContain('release:check --release --tag "$RELEASE_TAG"')
    expect(release).toContain('gh release view "$RELEASE_TAG"')
    expect(release).toContain('--draft --verify-tag')
    expect(release).not.toMatch(/gh release (edit|upload|delete)|--clobber/)
  })

  it('build every package and gate the names before releasing', () => {
    expect(android).toContain('android build --ci --apk --aab --target aarch64')
    expect(android).toContain('--release --require "apk:arm64-v8a,aab:arm64-v8a"')
    expect(release).toContain('--release --require "apk:arm64-v8a,aab:arm64-v8a,nsis:x64,appimage:amd64,deb:amd64,rpm:x86_64"')
    expect(release).toContain('sha256sum --check --strict SHA256SUMS.txt')
    expect(android).toContain("versionCode='$expected_code'")
    expect(release).toMatch(/needs: \[validate, android, desktop\]/)
  })

  it('build Windows and Linux on their own runners and run the Rust tests on Windows', () => {
    expect(desktop).not.toMatch(/macos-|apple-darwin/)
    expect(desktop).toContain('require: nsis:x64')
    expect(desktop).toContain('require: appimage:amd64,deb:amd64,rpm:x86_64')
    expect(desktop).toContain('bun run build:desktop ${{ matrix.platform }}')
    expect(desktop).toMatch(/if: runner\.os == 'Windows'[\s\S]*cargo test/)
    expect(desktop).not.toContain('secrets.')
  })

  it('take signing material only from secrets and grant write access only to the publish job', () => {
    expect(both).not.toMatch(/-----BEGIN|password:[ \t]*['"]?\w/i)
    for (const secret of ['ANDROID_KEYSTORE_BASE64', 'ANDROID_KEY_PASSWORD']) {
      expect(release).toContain(`secrets.${secret}`)
    }
    expect(release).not.toMatch(/WINDOWS_CERTIFICATE|APPLE_/)
    expect(release.match(/contents: write/g)?.length).toBe(1)
    expect(ci + android + desktop).not.toContain('contents: write')
    for (const wf of [ci, release, android, desktop]) expect(wf).toMatch(/^permissions:\n {2}contents: read/m)
  })
})

describe('release tag with the release PR', () => {
  const tagWf = read('.github/workflows/release-tag.yml')
  const release = read('.github/workflows/release.yml')
  const ci = read('.github/workflows/ci.yml')

  it('runs when VERSION changes on master and only tags an untagged version', () => {
    expect(tagWf).toMatch(/^on:\n {2}push:\n {4}branches: \[master\]\n {4}paths: \[VERSION\]/m)
    expect(tagWf).toContain("if: github.ref == 'refs/heads/master'")
    expect(tagWf).toContain('git rev-parse -q --verify "refs/tags/$tag"')
    // The full release gate, bump check included, runs before the tag exists.
    const lines = tagWf.split('\n')
    const at = (s: string) => lines.findIndex((l) => l.includes(s))
    expect(at('bun run release:check --release --tag "$tag"')).toBeGreaterThan(at('git rev-parse -q --verify'))
    expect(at('git tag "$tag" "$GITHUB_SHA"')).toBeGreaterThan(at('bun run release:check --release --tag "$tag"'))
    expect(tagWf).toContain('fetch-depth: 0')
    // Never moves, deletes or force-pushes a tag.
    expect(tagWf).not.toMatch(/git tag (-f|--force|-d)|git push[^\n]*(--force|-f\b|--delete|:refs)/)
  })

  it('calls release.yml with the new tag and only the signing secrets', () => {
    expect(tagWf).toContain('uses: ./.github/workflows/release.yml')
    expect(tagWf).toContain('tag: ${{ needs.tag.outputs.tag }}')
    expect(tagWf).toContain("if: needs.tag.outputs.tag != ''")
    expect(tagWf).not.toContain('secrets: inherit')
    const passed = [...tagWf.matchAll(/^ {6}(\w+): \$\{\{ secrets\.(\w+) \}\}$/gm)].map((m) => m[1])
    const declared = [...release.matchAll(/^ {6}(\w+):\n {8}required: false$/gm)].map((m) => m[1])
    expect(passed.length).toBe(4)
    expect(passed).toEqual(declared)
  })

  it('grants write access only to the tag job and the called release', () => {
    expect(tagWf).toMatch(/^permissions:\n {2}contents: read/m)
    expect(tagWf.match(/contents: write/g)?.length).toBe(2)
    for (const u of [...tagWf.matchAll(/uses:\s*(\S+)/g)].map((m) => m[1]!)) {
      expect(u).toMatch(/^([\w.-]+\/[\w.-]+@[0-9a-f]{40}|\.\/\.github\/workflows\/release\.yml)$/)
    }
    expect(tagWf).not.toMatch(/\b(npm|npx|pnpm|yarn)\b|setup-node/)
    expect(tagWf).not.toMatch(/bun install(?! --frozen-lockfile)/)
  })

  it('lets release.yml take the tag from its caller and use it everywhere', () => {
    expect(release).toMatch(/^ {2}workflow_call:\n {4}inputs:\n {6}tag:/m)
    expect(release).toContain("RELEASE_TAG: ${{ inputs.tag || (github.ref_type == 'tag' && github.ref_name) || '' }}")
    // In a called workflow GITHUB_REF_NAME is the caller's branch, so nothing may use it as the tag.
    expect(release).not.toMatch(/--tag "\$GITHUB_REF_NAME"|gh release (view|create) "\$GITHUB_REF_NAME"/)
    expect(release).toContain('gh release create "$RELEASE_TAG"')
  })

  it('gives CI the tags and history the bump check needs', () => {
    expect(ci).toMatch(/fetch-depth: 0 # tags and history/)
  })
})

describe('shared Android build', () => {
  const ci = read('.github/workflows/ci.yml')
  const release = read('.github/workflows/release.yml')
  const android = read('.github/workflows/android-build.yml')
  // The text of one top-level job (two-space indent) up to the next job or the end.
  const job = (wf: string, name: string) => {
    const lines = wf.split('\n')
    const start = lines.indexOf(`  ${name}:`)
    if (start < 0) return ''
    const end = lines.findIndex((l, i) => i > start && /^ {2}[\w-]+:$/.test(l))
    return lines.slice(start, end < 0 ? undefined : end).join('\n')
  }
  const passedSecrets = (text: string) => [...text.matchAll(/^ {6}(\w+): \$\{\{ secrets\.(\w+) \}\}$/gm)].map((m) => [m[1], m[2]])

  it('is used by the release with only the release signing secrets', () => {
    const rel = job(release, 'android')
    expect(rel).toContain('uses: ./.github/workflows/android-build.yml')
    expect(rel).toContain('needs: validate')
    expect(rel).toContain('debug: false')
    // The publish job needs this job by its ID and downloads release-*-* artifacts.
    expect(release).toMatch(/needs: \[validate, android, desktop\]/)
    expect(rel).toContain('artifact-name: release-android-arm64')
    expect(release).toContain('pattern: release-*-*')
    const names = ['ANDROID_KEYSTORE_BASE64', 'ANDROID_KEYSTORE_PASSWORD', 'ANDROID_KEY_ALIAS', 'ANDROID_KEY_PASSWORD']
    expect(passedSecrets(rel)).toEqual(names.map((n) => [n, n]))
  })

  it('is used by CI for a debug APK with only the debug keystore secret', () => {
    const c = job(ci, 'android')
    expect(c).toContain('uses: ./.github/workflows/android-build.yml')
    expect(c).toContain('debug: true')
    expect(c).toContain('retention-days: 7')
    expect(passedSecrets(c)).toEqual([['ANDROID_DEBUG_KEYSTORE_BASE64', 'ANDROID_DEBUG_KEYSTORE_BASE64']])
    expect(android).toContain('android build --ci --debug --apk --target aarch64')
    expect(android).toContain('release:manifest --check --require "apk:arm64-v8a"')
  })

  it('never passes every secret or defines its own concurrency group', () => {
    expect(ci + release).not.toContain('secrets: inherit')
    // A called workflow in its caller's concurrency group would wait for its caller.
    expect(android).not.toMatch(/^concurrency:/m)
    expect(android).toMatch(/^on:\n {2}workflow_call:/m)
  })

  it('caches Gradle with the GitHub cache only and retries rate-limited downloads', () => {
    expect(android).toMatch(/uses: gradle\/actions\/setup-gradle@[0-9a-f]{40} # v\d/)
    expect(android).toContain('cache-provider: basic')
    // Gradle 9 treats HTTP 408 and 429 as transient and reads these system properties.
    expect(android).toContain('systemProp.org.gradle.internal.repository.max.tentatives=8')
    expect(android).toContain('systemProp.org.gradle.internal.repository.initial.backoff=2000')
  })

  it('strips Rust debug info only in the debug build step', () => {
    const lines = android.split('\n')
    const at = (s: string) => lines.findIndex((l) => l.includes(s))
    const debugStep = at('name: Build debug APK (arm64)')
    const releaseStep = at('name: Build release APK and AAB (arm64)')
    expect(debugStep).toBeGreaterThan(0)
    expect(releaseStep).toBeGreaterThan(debugStep)
    for (const v of ['CARGO_PROFILE_DEV_DEBUG', 'CARGO_PROFILE_DEV_STRIP']) {
      expect(android.match(new RegExp(`${v}:`, 'g'))?.length).toBe(1)
      expect(at(`${v}:`)).toBeGreaterThan(debugStep)
      expect(at(`${v}:`)).toBeLessThan(releaseStep)
    }
  })

  it('signs debug builds with the optional debug keystore and release builds only from secrets', () => {
    expect(android).toContain('"$HOME/.android/debug.keystore"')
    expect(android).toContain("if: ${{ !inputs.debug && env.HAS_ANDROID_KEYSTORE == 'true' }}")
    expect(android).not.toMatch(/-----BEGIN|password:[ \t]*['"]?\w/i)
  })

  it('requires a signed APK for a real release but not for a dry run', () => {
    // Android cannot install an unsigned APK, so a tagged release must not ship one.
    expect(android).toMatch(/ {6}require-signing:\n(.*\n){1,2} {8}type: boolean\n {8}default: false/)
    const lines = android.split('\n')
    const guard = lines.findIndex((l) => l.includes('name: Require a release keystore'))
    const checkout = lines.findIndex((l) => l.includes('uses: actions/checkout@'))
    expect(guard).toBeGreaterThan(0)
    expect(guard).toBeLessThan(checkout)
    expect(lines[guard + 1]).toContain("if: ${{ !inputs.debug && inputs.require-signing && env.HAS_ANDROID_KEYSTORE != 'true' }}")
    expect(android).toMatch(/Require a release keystore[\s\S]*?exit 1/)
    // Same condition as release.yml's RELEASE_TAG: a tag call or tag push, not workflow_dispatch.
    expect(job(release, 'android')).toContain("require-signing: ${{ inputs.tag != '' || github.ref_type == 'tag' }}")
    expect(job(ci, 'android')).not.toContain('require-signing')
  })

  it('verifies the signature of every signed APK and AAB', () => {
    expect(android).toContain('name: Verify signatures')
    expect(android).toContain('"$ANDROID_HOME/build-tools/$ANDROID_BUILD_TOOLS/apksigner"')
    expect(android).toContain('for pkg in dist-artifacts/*.apk dist-artifacts/*.aab; do')
    expect(android).toContain('"$apksigner" verify --verbose "$pkg"')
    // jarsigner exits 0 for an unsigned jar, so its "jar verified." line is required.
    expect(android).toContain('verify="$(jarsigner -verify "$pkg")"')
    expect(android).toContain("grep -q '^jar verified' <<< \"$verify\"")
    expect(android).toContain('*_unsigned*)')
  })

  it('refuses unsigned or debug-signed release packages and records the certificate', () => {
    expect(android).toContain('RELEASE_BUILD: ${{ !inputs.debug }}')
    expect(android).toContain('REQUIRE_SIGNING: ${{ inputs.require-signing }}')
    expect(android).toContain('a release must be signed"; exit 1')
    expect(android).toContain('grep -q "CN=Android Debug" <<< "$certs"')
    expect(android).toContain('"$apksigner" verify --print-certs "$pkg"')
    expect(android).toContain('keytool -printcert -jarfile "$pkg"')
    expect(android).toContain('signing certificate SHA-256')
    expect(android).toContain('>> "$GITHUB_STEP_SUMMARY"')
  })

  it('skips the release-only lint check that downloads its tool at build time', () => {
    // lintVital fetched lint and Groovy from Maven Central on every release; a 429 there
    // failed the 1.2.1 release build.
    const gradle = read('src-tauri/gen/android/app/build.gradle.kts')
    expect(gradle).toMatch(/lint \{\s*checkReleaseBuilds = false\s*\}/)
  })
})

describe('release notes', () => {
  const file = (name: string) => parseReleaseFileName(name, BASE, '1.1.0')
  const artifacts = [
    file(`${BASE}_1.1.0_arm64-v8a.apk`),
    file(`${BASE}_1.1.0_arm64-v8a_unsigned.aab`),
  ]
  const section = [
    '### Fixed',
    '',
    '- Android APKs install.',
    '',
    '### Internal',
    '',
    '- Refactored the release script.',
    '',
    '### Added',
    '',
    '- A new chart.',
  ].join('\n')

  it('keeps only the Keep a Changelog groups, in their usual order', () => {
    expect(changeGroups(section)).toBe('### Added\n\n- A new chart.\n\n### Fixed\n\n- Android APKs install.')
    expect(changeGroups('### Added\n\n')).toBe('')
  })

  it('lists downloads by platform with their signing status', () => {
    const table = downloadsTable(artifacts)
    const rows = table.split('\n').filter((l) => l.startsWith(`| `) && l.includes(BASE))
    expect(rows).toEqual([
      `| Android arm64-v8a | APK (install on a phone) | \`${BASE}_1.1.0_arm64-v8a.apk\` | Yes |`,
      `| Android arm64-v8a | App bundle (for Google Play) | \`${BASE}_1.1.0_arm64-v8a_unsigned.aab\` | No |`,
    ])
    expect(table).toContain('SHA256SUMS.txt')
    expect(table).toContain('Android cannot install an unsigned APK')
    expect(table).not.toContain('Windows protected your PC')
    expect(downloadsTable([artifacts[0]])).not.toContain('unsigned APK')
  })

  it('lists Windows and Linux after Android and explains the Windows warning', () => {
    const desktop = [file(`${BASE}_1.1.0_amd64_unsigned.AppImage`), file(`${BASE}_1.1.0_x64_unsigned-setup.exe`), file(`${BASE}_1.1.0_arm64-v8a.apk`)]
    const table = downloadsTable(desktop)
    const at = (s: string) => table.indexOf(s)
    expect(at('| Android')).toBeLessThan(at('| Windows x64 | Installer'))
    expect(at('| Windows x64')).toBeLessThan(at('| Linux amd64 | AppImage'))
    expect(table).toContain('Windows protected your PC')
    expect(table).not.toContain('unsigned APK')
  })

  it('links to the diff since the previous release, or the changelog for the first one', () => {
    const notes = buildReleaseNotes({ section, artifacts, repo: 'o/r', tag: 'v1.1.0', previousTag: 'v1.0.0' })
    expect(notes.startsWith("## What's changed\n\n### Added")).toBe(true)
    expect(notes).not.toContain('Internal')
    expect(notes).toContain('## Downloads')
    expect(notes).toContain('https://github.com/o/r/compare/v1.0.0...v1.1.0')
    const first = buildReleaseNotes({ section: '', artifacts, repo: 'o/r', tag: 'v1.0.0' })
    expect(first).toContain('No user-facing changes.')
    expect(first).toContain('https://github.com/o/r/blob/v1.0.0/CHANGELOG.md')
  })

  it('are built in the release publish job from the manifest', () => {
    const release = read('.github/workflows/release.yml')
    expect(JSON.parse(read('package.json')).scripts['release:notes']).toBe('bun scripts/release-notes.ts')
    expect(release).toContain('bun run release:notes --tag "$RELEASE_TAG" --out release-notes.md')
    const notesStep = release.indexOf('name: Release notes')
    expect(notesStep).toBeGreaterThan(release.indexOf('bun run release:manifest'))
    expect(notesStep).toBeLessThan(release.indexOf('--notes-file release-notes.md'))
  })
})
