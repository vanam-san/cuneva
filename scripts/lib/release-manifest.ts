/**
 * Release name gate, checksums and the JSON release manifest.
 *
 * Every file published with a release must be named
 * `<Base>_<VERSION>_<arch>[_<locale>][_unsigned][_debug]<ext>`, e.g.
 * `Tauri_Vue_UI_Template_1.0.0_x64-setup.exe` or `Tauri_Vue_UI_Template_1.0.0_arm64-v8a.apk`.
 * `parseReleaseFileName` rejects anything else (generic names such as `setup.exe` or
 * `app-release.apk`, another version, an architecture that does not fit the format),
 * so a release cannot ship a file without its version in the name.
 *
 * Pure functions only; tested in src/__tests__/phase5.test.ts.
 */

export type Platform = 'windows' | 'macos' | 'linux' | 'android'
export type Format = 'nsis' | 'msi' | 'dmg' | 'appimage' | 'deb' | 'rpm' | 'apk' | 'aab'

interface FormatRule {
  format: Format
  suffix: string
  platform: Platform
  /** Architecture labels the tooling really produces for this format. */
  arches: string[]
  locale?: boolean
}

const RULES: FormatRule[] = [
  { format: 'nsis', suffix: '-setup.exe', platform: 'windows', arches: ['x64', 'x86', 'arm64'] },
  { format: 'msi', suffix: '.msi', platform: 'windows', arches: ['x64', 'x86', 'arm64'], locale: true },
  { format: 'dmg', suffix: '.dmg', platform: 'macos', arches: ['aarch64', 'x64', 'universal'] },
  { format: 'appimage', suffix: '.AppImage', platform: 'linux', arches: ['amd64', 'aarch64'] },
  { format: 'deb', suffix: '.deb', platform: 'linux', arches: ['amd64', 'arm64', 'i386'] },
  { format: 'rpm', suffix: '.rpm', platform: 'linux', arches: ['x86_64', 'aarch64', 'i686'] },
  { format: 'apk', suffix: '.apk', platform: 'android', arches: ['arm64-v8a', 'armeabi-v7a', 'x86_64', 'x86', 'universal'] },
  { format: 'aab', suffix: '.aab', platform: 'android', arches: ['arm64-v8a', 'armeabi-v7a', 'x86_64', 'x86', 'universal'] },
]

export interface ParsedReleaseFile {
  filename: string
  platform: Platform
  format: Format
  architecture: string
  locale?: string
  signed: boolean
  debug: boolean
}

/** Parses a release file name, or throws with the reason it is not acceptable. */
export function parseReleaseFileName(filename: string, base: string, version: string): ParsedReleaseFile {
  const prefix = `${base}_${version}_`
  if (!filename.startsWith(prefix)) {
    throw new Error(`${filename}: name must start with "${prefix}" (product and version ${version})`)
  }
  const rule = RULES.find((r) => filename.endsWith(r.suffix))
  if (!rule) throw new Error(`${filename}: not a release package type (${RULES.map((r) => r.suffix).join(', ')})`)

  const rest = filename.slice(prefix.length, filename.length - rule.suffix.length)
  // Architectures may contain underscores (x86_64), so match the known labels first.
  const architecture = [...rule.arches]
    .sort((a, b) => b.length - a.length)
    .find((a) => rest === a || rest.startsWith(`${a}_`))
  if (!architecture) {
    throw new Error(`${filename}: "${rest.split('_')[0]}" is not a ${rule.format} architecture (${rule.arches.join(', ')})`)
  }
  const parts = rest === architecture ? [] : rest.slice(architecture.length + 1).split('_')
  let locale: string | undefined
  if (rule.locale && parts[0] && /^[a-z]{2}-[A-Z]{2}$/.test(parts[0])) locale = parts.shift()
  const unsigned = parts[0] === 'unsigned' && !!parts.shift()
  const debug = parts[0] === 'debug' && !!parts.shift()
  if (parts.length) throw new Error(`${filename}: unexpected qualifier "${parts.join('_')}"`)

  return { filename, platform: rule.platform, format: rule.format, architecture, locale, signed: !unsigned && !debug, debug }
}

export interface ReleaseArtifact {
  platform: Platform
  architecture: string
  format: Format
  filename: string
  size: number
  sha256: string
  signed: boolean
  debug: boolean
}

export interface ReleaseManifest {
  application: string
  version: string
  tag?: string
  releaseDate: string
  artifacts: ReleaseArtifact[]
}

export function buildManifest(input: {
  application: string
  version: string
  tag?: string
  releaseDate: string
  files: { parsed: ParsedReleaseFile; size: number; sha256: string }[]
}): ReleaseManifest {
  for (const f of input.files) {
    if (!/^[0-9a-f]{64}$/.test(f.sha256)) throw new Error(`${f.parsed.filename}: invalid SHA-256 "${f.sha256}"`)
  }
  const artifacts = input.files
    .map(({ parsed, size, sha256 }) => ({
      platform: parsed.platform,
      architecture: parsed.architecture,
      format: parsed.format,
      filename: parsed.filename,
      size,
      sha256,
      signed: parsed.signed,
      debug: parsed.debug,
    }))
    .sort((a, b) => a.filename.localeCompare(b.filename))
  return {
    application: input.application,
    version: input.version,
    ...(input.tag ? { tag: input.tag } : {}),
    releaseDate: input.releaseDate,
    artifacts,
  }
}

/** `sha256sum`-compatible lines (`<hash>  <file>`), sorted by file name. */
export function sha256SumsText(artifacts: Pick<ReleaseArtifact, 'filename' | 'sha256'>[]): string {
  return [...artifacts]
    .sort((a, b) => a.filename.localeCompare(b.filename))
    .map((a) => `${a.sha256}  ${a.filename}\n`)
    .join('')
}

/**
 * Required outputs, as `format` or `format:arch` (e.g. `dmg:aarch64`). Returns the
 * requirements no artifact satisfies, so a release with a failed target is refused.
 */
export function missingRequirements(artifacts: Pick<ReleaseArtifact, 'format' | 'architecture'>[], required: string[]): string[] {
  return required.filter((req) => {
    const [format, arch] = req.split(':')
    return !artifacts.some((a) => a.format === format && (!arch || a.architecture === arch))
  })
}
