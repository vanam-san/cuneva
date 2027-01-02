/**
 * Builds Cuneva for Windows or Linux and collects the packages (`bun run build:desktop`). In Docker:
 *
 *   ./scripts/docker.ps1 bun run build:desktop linux              # AppImage, deb, rpm
 *   ./scripts/docker.ps1 -Windows bun run build:desktop windows   # setup.exe, cross-compiled
 *
 * The same command runs natively in CI (.github/workflows/desktop-build.yml); on Linux the Windows
 * build goes through cargo-xwin.
 *
 * 1. Removes earlier packages of this target, so only this build is collected.
 * 2. Runs `tauri build` for x86_64. CARGO_BUILD_JOBS defaults to 4 to keep the host responsive.
 * 3. `bun run bundles:collect --desktop` copies them to dist-artifacts/ under release names.
 *
 * Linux packages need a glibc at least as new as the build machine's: releases are built on Ubuntu
 * 22.04 in CI. A local Docker build is for testing on a recent distribution.
 */
import { $ } from 'bun'
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const TARGETS = {
  windows: { triple: 'x86_64-pc-windows-msvc', bundles: 'nsis' },
  linux: { triple: 'x86_64-unknown-linux-gnu', bundles: 'appimage,deb,rpm' },
} as const

const name = process.argv[2]
if (name !== 'windows' && name !== 'linux') {
  console.error('Usage: bun run build:desktop windows|linux')
  process.exit(2)
}
if (name === 'linux' && process.platform !== 'linux') {
  console.error('The Linux packages can only be built on Linux (use the Docker dev image).')
  process.exit(2)
}
const { triple, bundles } = TARGETS[name]

rmSync(join(root, 'src-tauri/target', triple, 'release/bundle'), { recursive: true, force: true })

process.env.CARGO_BUILD_JOBS ??= '4'
const runner = name === 'windows' && process.platform !== 'win32' ? ['--runner', 'cargo-xwin'] : []
await $`bun run tauri build --ci ${runner} --target ${triple} --bundles ${bundles}`.cwd(root)
await $`bun run bundles:collect --desktop`.cwd(root)
