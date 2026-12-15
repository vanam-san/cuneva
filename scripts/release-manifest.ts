/**
 * Writes SHA256SUMS.txt and release-manifest.json for the packages in a folder
 * (`bun run release:manifest`), computed from the files themselves.
 *
 * Every file in the folder must pass the release name gate (product, VERSION and a
 * real architecture in the name; see scripts/lib/release-manifest.ts). Anything else
 * fails the run, so generic or mis-versioned files are never published.
 *
 * Options:
 *   --dir <dir>          folder to scan (default dist-artifacts)
 *   --release            reject debug builds
 *   --require <list>     comma-separated `format` or `format:arch` that must be present,
 *                        e.g. nsis,msi,dmg:aarch64,dmg:x64,appimage,deb,rpm,apk,aab
 *   --tag vX.Y.Z         recorded in the manifest
 *   --date <ISO-8601>    release date (default: now)
 *   --check              run every check and print the result, but write nothing
 *
 * Existing SHA256SUMS.txt / release-manifest.json are never overwritten.
 */
import { createHash } from 'node:crypto'
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { releaseBaseName } from './lib/bundle-names.ts'
import { buildManifest, missingRequirements, parseReleaseFileName, sha256SumsText, type ParsedReleaseFile } from './lib/release-manifest.ts'

const SUMS_FILE = 'SHA256SUMS.txt'
const MANIFEST_FILE = 'release-manifest.json'

const root = fileURLToPath(new URL('..', import.meta.url))
const args = process.argv.slice(2)
const option = (name: string) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined)
const dir = resolve(root, option('--dir') ?? 'dist-artifacts')
const release = args.includes('--release')
const checkOnly = args.includes('--check')
const required = (option('--require') ?? '').split(',').map((s) => s.trim()).filter(Boolean)

const version = readFileSync(join(root, 'VERSION'), 'utf8').trim()
const productName: string = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8')).productName
const base = releaseBaseName(productName)

const problems: string[] = []
if (!existsSync(dir)) {
  console.error(`FAIL ${relative(root, dir)} does not exist. Run bun run bundles:collect first.`)
  process.exit(1)
}
for (const out of checkOnly ? [] : [SUMS_FILE, MANIFEST_FILE]) {
  if (existsSync(join(dir, out))) problems.push(`${relative(root, join(dir, out))} already exists; refusing to overwrite`)
}

const files: { parsed: ParsedReleaseFile; size: number; sha256: string }[] = []
for (const entry of readdirSync(dir, { withFileTypes: true })) {
  if ([SUMS_FILE, MANIFEST_FILE].includes(entry.name)) continue
  if (!entry.isFile()) {
    problems.push(`${entry.name}: not a file`)
    continue
  }
  let parsed: ParsedReleaseFile
  try {
    parsed = parseReleaseFileName(entry.name, base, version)
  } catch (e) {
    problems.push((e as Error).message)
    continue
  }
  if (release && parsed.debug) problems.push(`${entry.name}: debug builds are not published`)
  const path = join(dir, entry.name)
  const size = statSync(path).size
  if (size === 0) problems.push(`${entry.name}: empty file`)
  const sha256 = createHash('sha256').update(readFileSync(path)).digest('hex')
  files.push({ parsed, size, sha256 })
}

if (files.length === 0 && problems.length === 0) problems.push(`no release packages in ${relative(root, dir)}`)
for (const m of missingRequirements(files.map((f) => f.parsed), required)) problems.push(`required output missing: ${m}`)

if (problems.length) {
  for (const p of problems) console.error(`FAIL ${p}`)
  process.exit(1)
}

const manifest = buildManifest({
  application: productName,
  version,
  tag: option('--tag'),
  releaseDate: option('--date') ?? new Date().toISOString(),
  files,
})
if (!checkOnly) {
  writeFileSync(join(dir, SUMS_FILE), sha256SumsText(manifest.artifacts))
  writeFileSync(join(dir, MANIFEST_FILE), `${JSON.stringify(manifest, null, 2)}\n`)
}
for (const a of manifest.artifacts) {
  console.log(`${a.sha256}  ${a.filename}  (${a.platform} ${a.architecture} ${a.format}${a.signed ? ', signed' : ', unsigned'})`)
}
console.log(
  checkOnly
    ? `Check passed for ${manifest.artifacts.length} files; nothing written.`
    : `Wrote ${relative(root, join(dir, SUMS_FILE))} and ${relative(root, join(dir, MANIFEST_FILE))} for ${manifest.artifacts.length} files.`,
)
