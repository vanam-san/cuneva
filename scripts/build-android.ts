/**
 * Builds Cuneva for Android and collects the packages (`bun run build:android`). Run it in the
 * Android toolchain container, never on the host:
 *
 *   ./scripts/docker.ps1 -Android bun run build:android          # release APK + AAB, arm64-v8a
 *   ./scripts/docker.ps1 -Android bun run build:android:debug    # debug APK, x86_64 (emulator)
 *
 * 1. Removes Gradle's previous outputs of the same build type, so only this build is collected.
 * 2. Runs `tauri android build` (release: --apk --aab --target aarch64; debug: --debug --apk
 *    --target x86_64). CARGO_BUILD_JOBS defaults to 4 to keep the host responsive.
 * 3. `bun run bundles:collect --only <type>` copies the outputs to dist-artifacts/ under release
 *    names (Cuneva_<version>_<abi>[_unsigned|_debug].<apk|aab>); it never overwrites a file.
 * 4. Release only: `bun run release:manifest --release --require apk:arm64-v8a,aab:arm64-v8a`
 *    writes SHA256SUMS.txt and release-manifest.json next to them.
 *
 * Release signing: src-tauri/gen/android/keystore.properties or the ANDROID_KEYSTORE_PATH,
 * ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS and ANDROID_KEY_PASSWORD environment variables
 * (see app/build.gradle.kts). Without them the release packages are named `_unsigned`.
 */
import { $ } from 'bun'
import { existsSync, readdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const debug = process.argv.includes('--debug')
const type = debug ? 'debug' : 'release'
const outputs = join(root, 'src-tauri/gen/android/app/build/outputs')

if (!process.env.ANDROID_HOME || !process.env.NDK_HOME) {
  console.error('ANDROID_HOME and NDK_HOME are not set: run this in the Android container (./scripts/docker.ps1 -Android …).')
  process.exit(2)
}

// 1. Stale outputs of this build type: Gradle build folders only (git-ignored, regenerated).
for (const kind of ['apk', 'bundle']) {
  const dir = join(outputs, kind)
  if (!existsSync(dir)) continue
  for (const flavor of readdirSync(dir)) {
    // apk/<flavor>/<type>/… and bundle/<flavor><Type>/…
    for (const target of [join(dir, flavor, type), ...(flavor.toLowerCase().endsWith(type) ? [join(dir, flavor)] : [])]) {
      if (existsSync(target)) rmSync(target, { recursive: true, force: true })
    }
  }
}

// 2. Build.
process.env.CARGO_BUILD_JOBS ??= '4'
const args = debug ? ['--debug', '--apk', '--target', 'x86_64'] : ['--apk', '--aab', '--target', 'aarch64']
await $`bun run tauri android build --ci ${args}`.cwd(root)

// 3. Collect under release names.
await $`bun run bundles:collect --only ${type}`.cwd(root)

// 4. Checksums and manifest (release only).
if (!debug) await $`bun run release:manifest --release --require apk:arm64-v8a,aab:arm64-v8a`.cwd(root)
