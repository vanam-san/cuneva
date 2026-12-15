/**
 * Collects real build outputs into `dist-artifacts/` under versioned, space-free names
 * (`bun run bundles:collect`), e.g.
 *
 *   src-tauri/target/release/bundle/deb/Tauri Vue UI Template_1.0.0_amd64.deb
 *     → dist-artifacts/Tauri_Vue_UI_Template_1.0.0_amd64.deb
 *   src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
 *     → dist-artifacts/Tauri_Vue_UI_Template_1.0.0_arm64-v8a_unsigned.apk
 *
 * Rules: only files that exist are collected (nothing is invented); every version must
 * match VERSION; Android ABIs are read from the archive itself; debug builds get a
 * `_debug` suffix; an existing file in the output folder is never overwritten.
 * Every target name must also pass the release name gate (scripts/lib/release-manifest.ts).
 * Checksums and the JSON manifest come from `bun run release:manifest`.
 *
 * Options: --out <dir> (default dist-artifacts), --dry-run, --unsigned (mark desktop
 * bundles `_unsigned`: use when they were built without code-signing credentials).
 */
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { basename, join, relative, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  androidAbiLabel,
  androidVariant,
  hasJarSignature,
  parseDesktopBundle,
  releaseBaseName,
  releaseFileName,
  type BundleName,
} from './lib/bundle-names.ts'
import { parseReleaseFileName } from './lib/release-manifest.ts'

const root = fileURLToPath(new URL('..', import.meta.url))
const args = process.argv.slice(2)
const outDir = resolve(root, args.includes('--out') ? args[args.indexOf('--out') + 1]! : 'dist-artifacts')
const dryRun = args.includes('--dry-run')
const unsignedDesktop = args.includes('--unsigned')

const version = readFileSync(join(root, 'VERSION'), 'utf8').trim()
const productName: string = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8')).productName
const base = releaseBaseName(productName)

function walk(dir: string, out: string[] = []): string[] {
  if (!existsSync(dir)) return out
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    // `.app` bundles are folders; they ship inside the DMG.
    if (entry.isDirectory() && !entry.name.endsWith('.app')) walk(full, out)
    else if (entry.isFile()) out.push(full)
  }
  return out
}

/** ZIP entry names from the central directory (names are stored uncompressed). */
function zipEntryNames(file: string): string[] {
  const buf = readFileSync(file)
  const names: string[] = []
  for (let i = buf.indexOf('PK\x01\x02'); i !== -1; i = buf.indexOf('PK\x01\x02', i + 4)) {
    const nameLen = buf.readUInt16LE(i + 28)
    names.push(buf.toString('utf8', i + 46, i + 46 + nameLen))
  }
  return names
}

type Found = { source: string; bundle: BundleName }
const found: Found[] = []
const problems: string[] = []

// Desktop bundles: src-tauri/target/[<triple>/]{debug,release}/bundle/<kind>/<file>
for (const file of walk(join(root, 'src-tauri/target'))) {
  const parts = relative(root, file).split(sep)
  const b = parts.indexOf('bundle')
  if (b < 1) continue
  const bundle = parseDesktopBundle(basename(file), productName)
  if (!bundle) continue
  const qualifiers = [bundle.variant, unsignedDesktop && 'unsigned', parts[b - 1] === 'debug' && 'debug'].filter(Boolean)
  bundle.variant = qualifiers.length ? qualifiers.join('_') : undefined
  found.push({ source: file, bundle })
}

// Android: Gradle outputs under src-tauri/gen/android/app/build/outputs/{apk,bundle}.
for (const file of walk(join(root, 'src-tauri/gen/android/app/build/outputs'))) {
  const kind = file.endsWith('.apk') ? 'apk' : file.endsWith('.aab') ? 'aab' : undefined
  if (!kind) continue
  const entries = zipEntryNames(file)
  const arch = androidAbiLabel(entries)
  if (!arch) {
    problems.push(`${relative(root, file)}: no native libraries found, cannot tell the ABI`)
    continue
  }
  let variant = androidVariant(basename(file)) ?? (/[\\/]debug[\\/]/.test(file) ? 'debug' : undefined)
  // Gradle names an unsigned AAB like a signed one; check the archive instead.
  if (kind === 'aab' && !variant && !hasJarSignature(entries)) variant = 'unsigned'
  found.push({ source: file, bundle: { kind, version, arch, variant } })
}

for (const { source, bundle } of found) {
  if (bundle.version !== version) problems.push(`${relative(root, source)}: version ${bundle.version} does not match VERSION ${version}`)
}
const targets = new Map<string, string>()
for (const { source, bundle } of found) {
  const name = releaseFileName(base, bundle)
  try {
    parseReleaseFileName(name, base, version)
  } catch (e) {
    problems.push((e as Error).message)
  }
  if (targets.has(name)) problems.push(`${name}: produced by both ${relative(root, targets.get(name)!)} and ${relative(root, source)}`)
  targets.set(name, source)
  if (existsSync(join(outDir, name))) problems.push(`${relative(root, join(outDir, name))} already exists; refusing to overwrite`)
}

if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`)
  process.exit(1)
}
if (targets.size === 0) {
  console.error('No build outputs found. Run a Tauri build first.')
  process.exit(1)
}

if (!dryRun) mkdirSync(outDir, { recursive: true })
for (const [name, source] of targets) {
  const mib = (statSync(source).size / 1024 / 1024).toFixed(2)
  if (!dryRun) copyFileSync(source, join(outDir, name))
  console.log(`${dryRun ? 'would copy' : 'copied'} ${relative(root, source)} → ${relative(root, join(outDir, name))} (${mib} MiB)`)
}
