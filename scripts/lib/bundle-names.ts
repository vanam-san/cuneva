/**
 * Maps the file names Tauri (and Gradle, for Android) give to build outputs onto the
 * project's release naming: `<Product_Name>_<version>_<arch>[_<variant>].<ext>`, with
 * underscores instead of spaces, e.g. `Tauri_Vue_UI_Template_1.0.0_amd64.deb`.
 *
 * Pure functions only, so the rules are unit-tested (src/__tests__/phase4.test.ts).
 */

export type BundleKind = 'deb' | 'rpm' | 'appimage' | 'msi' | 'nsis' | 'dmg' | 'apk' | 'aab'

export interface BundleName {
  kind: BundleKind
  version: string
  /** Architecture as it appears in the release name (amd64, x86_64, x64, aarch64, arm64-v8a, …). */
  arch: string
  /** Extra qualifier: `en-US` for MSI, `debug` / `unsigned` for unsigned or debug builds. */
  variant?: string
}

/** "Tauri Vue UI Template" → "Tauri_Vue_UI_Template". */
export function releaseBaseName(productName: string): string {
  return productName.trim().replace(/[^A-Za-z0-9.-]+/g, '_').replace(/^_+|_+$/g, '')
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const SEMVER = String.raw`(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)`

/**
 * Parses a desktop bundle name produced by the Tauri bundler for `productName`.
 * Returns undefined for files that are not release bundles (e.g. `.sig`, folders).
 */
export function parseDesktopBundle(fileName: string, productName: string): BundleName | undefined {
  const p = escape(productName)
  const patterns: [BundleKind, RegExp, (m: RegExpMatchArray) => Omit<BundleName, 'kind'>][] = [
    ['deb', new RegExp(`^${p}_${SEMVER}_([a-z0-9]+)\\.deb$`), (m) => ({ version: m[1]!, arch: m[2]! })],
    ['rpm', new RegExp(`^${p}-${SEMVER.replace('-[', '~[')}-\\d+\\.([a-z0-9_]+)\\.rpm$`), (m) => ({ version: m[1]!, arch: m[2]! })],
    ['appimage', new RegExp(`^${p}_${SEMVER}_([a-z0-9_]+)\\.AppImage$`), (m) => ({ version: m[1]!, arch: m[2]! })],
    ['msi', new RegExp(`^${p}_${SEMVER}_([a-z0-9]+)_([A-Za-z-]+)\\.msi$`), (m) => ({ version: m[1]!, arch: m[2]!, variant: m[3]! })],
    ['nsis', new RegExp(`^${p}_${SEMVER}_([a-z0-9]+)-setup\\.exe$`), (m) => ({ version: m[1]!, arch: m[2]! })],
    ['dmg', new RegExp(`^${p}_${SEMVER}_([a-z0-9]+)\\.dmg$`), (m) => ({ version: m[1]!, arch: m[2]! })],
  ]
  for (const [kind, re, pick] of patterns) {
    const m = fileName.match(re)
    if (m) return { kind, ...pick(m) }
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

export function releaseFileName(base: string, b: BundleName): string {
  const variant = b.variant ? `_${b.variant}` : ''
  switch (b.kind) {
    case 'deb':
      return `${base}_${b.version}_${b.arch}${variant}.deb`
    case 'rpm':
      return `${base}_${b.version}_${b.arch}${variant}.rpm`
    case 'appimage':
      return `${base}_${b.version}_${b.arch}${variant}.AppImage`
    case 'msi':
      return `${base}_${b.version}_${b.arch}${variant}.msi`
    case 'nsis':
      return `${base}_${b.version}_${b.arch}${variant}-setup.exe`
    case 'dmg':
      return `${base}_${b.version}_${b.arch}${variant}.dmg`
    case 'apk':
      return `${base}_${b.version}_${b.arch}${variant}.apk`
    case 'aab':
      return `${base}_${b.version}_${b.arch}${variant}.aab`
  }
}
