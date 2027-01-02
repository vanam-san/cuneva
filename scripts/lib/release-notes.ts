/**
 * GitHub release notes: what changed, which file to download, and a link to the full diff.
 *
 * Built after the packages exist (`bun run release:notes`), so the Downloads table lists
 * the real files from release-manifest.json and says which are unsigned.
 *
 * Pure functions only; tested in src/__tests__/phase5.test.ts.
 */
import type { Format, Platform, ReleaseArtifact } from './release-manifest.ts'

/** Keep a Changelog groups that belong in release notes, in this order. */
const CHANGE_GROUPS = ['Added', 'Changed', 'Deprecated', 'Removed', 'Fixed', 'Security']

const PLATFORMS: Record<Platform, string> = { android: 'Android', windows: 'Windows', linux: 'Linux' }
const PLATFORM_ORDER: Platform[] = ['android', 'windows', 'linux']
const FORMATS: Record<Format, string> = {
  apk: 'APK (install on a phone)',
  aab: 'App bundle (for Google Play)',
  nsis: 'Installer',
  appimage: 'AppImage (runs without installing)',
  deb: 'Package for Debian, Ubuntu and Mint',
  rpm: 'Package for Fedora and openSUSE',
}
const FORMAT_ORDER = Object.keys(FORMATS) as Format[]

/**
 * The changelog groups (`### Added`, `### Fixed`, …) of a CHANGELOG section, in
 * Keep a Changelog order. Any other `###` group is left out.
 */
export function changeGroups(section: string): string {
  const groups = new Map<string, string>()
  for (const part of section.split(/^(?=### )/m)) {
    const m = /^### ([^\n]+)\n([\s\S]*)$/.exec(part.trim() + '\n')
    if (!m) continue
    const name = m[1].trim()
    const body = m[2].trim()
    if (CHANGE_GROUPS.includes(name) && body) groups.set(name, body)
  }
  return CHANGE_GROUPS.filter((g) => groups.has(g))
    .map((g) => `### ${g}\n\n${groups.get(g)}`)
    .join('\n\n')
}

type Download = Pick<ReleaseArtifact, 'platform' | 'architecture' | 'format' | 'filename' | 'signed'>

/** Markdown table of the release files, by platform, plus a note when any are unsigned. */
export function downloadsTable(artifacts: Download[]): string {
  const rows = [...artifacts]
    .sort(
      (a, b) =>
        PLATFORM_ORDER.indexOf(a.platform) - PLATFORM_ORDER.indexOf(b.platform) ||
        FORMAT_ORDER.indexOf(a.format) - FORMAT_ORDER.indexOf(b.format) ||
        a.filename.localeCompare(b.filename),
    )
    .map((a) => `| ${PLATFORMS[a.platform]} ${a.architecture} | ${FORMATS[a.format]} | \`${a.filename}\` | ${a.signed ? 'Yes' : 'No'} |`)
  const lines = ['| Platform | Type | File | Signed |', '|---|---|---|---|', ...rows, '', 'Check downloads against `SHA256SUMS.txt`.']
  const unsigned = (p: Platform) => artifacts.some((a) => a.platform === p && !a.signed)
  if (unsigned('android')) lines.push('', 'The Android files were built without signing credentials: Android cannot install an unsigned APK.')
  if (unsigned('windows')) {
    lines.push('', 'The Windows installer is not code-signed, so Windows may show "Windows protected your PC". Check the file against `SHA256SUMS.txt`, then choose More info › Run anyway.')
  }
  return lines.join('\n')
}

export function buildReleaseNotes(input: {
  /** The CHANGELOG section for this version. */
  section: string
  artifacts: Download[]
  /** `owner/name` on GitHub. */
  repo: string
  tag: string
  /** The previous release tag, or undefined for the first release. */
  previousTag?: string
}): string {
  const changes = changeGroups(input.section)
  const link = input.previousTag
    ? `**Full changelog:** https://github.com/${input.repo}/compare/${input.previousTag}...${input.tag}`
    : `**Full changelog:** https://github.com/${input.repo}/blob/${input.tag}/CHANGELOG.md`
  return [
    "## What's changed",
    '',
    changes || 'No user-facing changes.',
    '',
    '## Downloads',
    '',
    downloadsTable(input.artifacts),
    '',
    link,
    '',
  ].join('\n')
}
