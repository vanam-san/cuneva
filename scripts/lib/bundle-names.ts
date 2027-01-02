/**
 * Maps the file names Gradle (Android) and the Tauri bundler (Windows, Linux) give to build outputs
 * onto the project's release naming: `<Product_Name>_<version>_<arch>[_<variant>].<ext>`, with
 * underscores instead of spaces, e.g. `Cuneva_1.0.0_arm64-v8a.apk` or `Cuneva_1.0.0_amd64.deb`.
 *
 * Pure functions only, so the rules are unit-tested (src/__tests__/phase4.test.ts).
 */

export type BundleKind = 'apk' | 'aab' | 'nsis' | 'appimage' | 'deb' | 'rpm'

export interface BundleName {
  kind: BundleKind
  version: string
  /** Architecture as it appears in the release name: an Android ABI, or x64, amd64, x86_64. */
  arch: string
  /** Extra qualifier: `debug` or `unsigned`. */
  variant?: string
}

/** "Cuneva" → "Cuneva"; spaces and other characters become underscores. */
export function releaseBaseName(productName: string): string {
  return productName.trim().replace(/[^A-Za-z0-9.-]+/g, '_').replace(/^_+|_+$/g, '')
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const SEMVER = String.raw`(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)`

/**
 * Parses a desktop package name produced by the Tauri bundler for `productName`. Returns undefined
 * for anything else (work folders, other files).
 */
export function parseDesktopBundle(fileName: string, productName: string): BundleName | undefined {
  const p = escape(productName)
  const patterns: [BundleKind, RegExp][] = [
    ['nsis', new RegExp(`^${p}_${SEMVER}_([a-z0-9]+)-setup\\.exe$`)],
    ['appimage', new RegExp(`^${p}_${SEMVER}_([a-z0-9_]+)\\.AppImage$`)],
    ['deb', new RegExp(`^${p}_${SEMVER}_([a-z0-9]+)\\.deb$`)],
    ['rpm', new RegExp(`^${p}-${SEMVER}-\\d+\\.([a-z0-9_]+)\\.rpm$`)],
  ]
  for (const [kind, re] of patterns) {
    const m = re.exec(fileName)
    if (m) return { kind, version: m[1]!, arch: m[2]! }
  }
  return undefined
}

const ANDROID_ABIS = ['arm64-v8a', 'armeabi-v7a', 'x86_64', 'x86'] as const

/**
 * Android ABI label from the native libraries packaged in an APK/AAB. The names are
 * read from the archive's (uncompressed) ZIP entry names, so the label reflects what
 * the file really contains: one ABI → its name, several → `universal`.
 */
export function androidAbiLabel(entryNames: Iterable<string>): string | undefined {
  const found = new Set<string>()
  for (const name of entryNames) {
    const m = name.match(/^(?:base\/)?lib\/([^/]+)\//)
    if (m && (ANDROID_ABIS as readonly string[]).includes(m[1]!)) found.add(m[1]!)
  }
  if (found.size === 0) return undefined
  return found.size === 1 ? [...found][0] : 'universal'
}

/** Debug / unsigned qualifier from Gradle's output name, e.g. `app-universal-release-unsigned.apk`. */
export function androidVariant(fileName: string): string | undefined {
  if (/-debug(\.|-)/.test(fileName)) return 'debug'
  if (/-unsigned\./.test(fileName)) return 'unsigned'
  return undefined
}

/**
 * True when the archive carries a JAR signature (`META-INF/*.RSA|DSA|EC`). App bundles
 * are signed this way; Gradle's AAB file name does not say whether it was signed.
 */
export function hasJarSignature(entryNames: Iterable<string>): boolean {
  for (const name of entryNames) if (/^META-INF\/[^/]+\.(RSA|DSA|EC)$/i.test(name)) return true
  return false
}

const EXTENSION: Record<BundleKind, string> = {
  apk: '.apk',
  aab: '.aab',
  nsis: '-setup.exe',
  appimage: '.AppImage',
  deb: '.deb',
  rpm: '.rpm',
}

export function releaseFileName(base: string, b: BundleName): string {
  const variant = b.variant ? `_${b.variant}` : ''
  return `${base}_${b.version}_${b.arch}${variant}${EXTENSION[b.kind]}`
}
