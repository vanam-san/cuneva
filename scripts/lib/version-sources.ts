/**
 * Reads and writes the files that carry the app version. Text rules live in
 * versioning.ts; this module only does the file and git I/O for the scripts.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import {
  readCargoLockVersion,
  readCargoTomlVersion,
  readJsonVersion,
  setCargoLockVersion,
  setCargoTomlVersion,
  setJsonVersion,
} from './versioning.ts'

/** The Rust crate whose Cargo.lock entry must follow VERSION. */
export const CRATE_NAME = 'tauri-vue-ui-template'

export interface VersionSource {
  path: string
  read: (text: string) => string | undefined
  write: (text: string, version: string) => string
}

/**
 * Every file synchronised with VERSION. tauri.conf.json also sets the macOS bundle
 * version, the Linux package versions and (through the Tauri CLI) Android
 * versionName/versionCode, so none of those need a separate edit.
 */
export const VERSION_SOURCES: VersionSource[] = [
  { path: 'package.json', read: readJsonVersion, write: setJsonVersion },
  { path: 'src-tauri/tauri.conf.json', read: readJsonVersion, write: setJsonVersion },
  { path: 'src-tauri/Cargo.toml', read: readCargoTomlVersion, write: setCargoTomlVersion },
  {
    path: 'src-tauri/Cargo.lock',
    read: (t) => readCargoLockVersion(t, CRATE_NAME),
    write: (t, v) => setCargoLockVersion(t, CRATE_NAME, v),
  },
]

export const readText = (root: string, path: string) => readFileSync(join(root, path), 'utf8')
export const writeText = (root: string, path: string, text: string) => writeFileSync(join(root, path), text)

export function readVersionFile(root: string): string {
  return readText(root, 'VERSION').trim()
}

/** `[path, version found]` for each synchronised file. */
export function readAllVersions(root: string): [string, string | undefined][] {
  return VERSION_SOURCES.map((s) => [s.path, s.read(readText(root, s.path))])
}

/**
 * Full messages of the commits after `fromRef` up to HEAD, or undefined when git or the ref is
 * not available (for example a shallow clone without tags).
 */
export function gitCommitMessages(root: string, fromRef: string): string[] | undefined {
  try {
    const r = Bun.spawnSync(['git', 'log', '--format=%B%x1e', `${fromRef}..HEAD`], { cwd: root, stdout: 'pipe', stderr: 'pipe' })
    if (r.exitCode !== 0) return undefined
    return r.stdout.toString().split('\x1e').map((m) => m.trim()).filter(Boolean)
  } catch {
    return undefined
  }
}

/** Local git tags, or undefined when git is not available or this is not a repository. */
export function gitTags(root: string): string[] | undefined {
  try {
    const r = Bun.spawnSync(['git', 'tag', '--list'], { cwd: root, stdout: 'pipe', stderr: 'pipe' })
    if (r.exitCode !== 0) return undefined
    return r.stdout.toString().split('\n').map((t) => t.trim()).filter(Boolean)
  } catch {
    return undefined
  }
}
