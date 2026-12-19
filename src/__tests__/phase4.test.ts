import { readFileSync } from 'node:fs'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { decideBackAction, handleBackPress, hasOpenOverlay } from '@/composables/useBackDismiss'
import {
  androidAbiLabel,
  androidVariant,
  hasJarSignature,
  parseDesktopBundle,
  releaseBaseName,
  releaseFileName,
} from '../../scripts/lib/bundle-names'

const PRODUCT = 'Cuneva'
const BASE = 'Cuneva'

describe('release bundle names', () => {
  it('replaces spaces with underscores in the base name', () => {
    expect(releaseBaseName(PRODUCT)).toBe(BASE)
    expect(releaseBaseName('  My  App 2 ')).toBe('My_App_2')
  })

  it.each([
    ['Cuneva_1.0.0_amd64.deb', 'Cuneva_1.0.0_amd64.deb'],
    ['Cuneva-1.0.0-1.x86_64.rpm', 'Cuneva_1.0.0_x86_64.rpm'],
    ['Cuneva_1.0.0_amd64.AppImage', 'Cuneva_1.0.0_amd64.AppImage'],
    ['Cuneva_1.0.0_x64_en-US.msi', 'Cuneva_1.0.0_x64_en-US.msi'],
    ['Cuneva_1.0.0_x64-setup.exe', 'Cuneva_1.0.0_x64-setup.exe'],
    ['Cuneva_1.0.0_aarch64.dmg', 'Cuneva_1.0.0_aarch64.dmg'],
  ])('maps the Tauri output %s', (tauriName, release) => {
    const parsed = parseDesktopBundle(tauriName, PRODUCT)
    expect(parsed?.version).toBe('1.0.0')
    expect(releaseFileName(BASE, parsed!)).toBe(release)
    expect(release).not.toContain(' ')
  })

  it('ignores files that are not release bundles', () => {
    expect(parseDesktopBundle('Cuneva_1.0.0_amd64.AppImage.sig', PRODUCT)).toBeUndefined()
    expect(parseDesktopBundle('Other App_1.0.0_amd64.deb', PRODUCT)).toBeUndefined()
    expect(parseDesktopBundle('bundle_dmg.sh', PRODUCT)).toBeUndefined()
  })

  it('labels Android archives by the ABIs they really contain', () => {
    expect(androidAbiLabel(['AndroidManifest.xml', 'lib/arm64-v8a/libcuneva_lib.so'])).toBe('arm64-v8a')
    expect(androidAbiLabel(['base/lib/arm64-v8a/libx.so', 'base/manifest/AndroidManifest.xml'])).toBe('arm64-v8a')
    expect(androidAbiLabel(['lib/arm64-v8a/a.so', 'lib/x86_64/a.so'])).toBe('universal')
    expect(androidAbiLabel(['classes.dex'])).toBeUndefined()
  })

  it('marks debug and unsigned Android builds', () => {
    expect(androidVariant('app-universal-debug.apk')).toBe('debug')
    expect(androidVariant('app-universal-release-unsigned.apk')).toBe('unsigned')
    expect(androidVariant('app-universal-release.aab')).toBeUndefined()
    expect(releaseFileName(BASE, { kind: 'apk', version: '1.0.0', arch: 'arm64-v8a', variant: 'unsigned' })).toBe(
      'Cuneva_1.0.0_arm64-v8a_unsigned.apk',
    )
    expect(releaseFileName(BASE, { kind: 'aab', version: '1.0.0', arch: 'arm64-v8a' })).toBe('Cuneva_1.0.0_arm64-v8a.aab')
  })

  it('tells signed and unsigned app bundles apart from their contents', () => {
    expect(hasJarSignature(['base/lib/arm64-v8a/a.so', 'META-INF/MANIFEST.MF'])).toBe(false)
    expect(hasJarSignature(['META-INF/MANIFEST.MF', 'META-INF/UPLOAD.SF', 'META-INF/UPLOAD.RSA'])).toBe(true)
  })
})

describe('Android back button', () => {
  afterEach(() => {
    document.body.innerHTML = ''
  })

  it('closes an overlay first, then goes back, then exits', () => {
    expect(decideBackAction({ overlayOpen: true, canGoBack: true })).toBe('close-overlay')
    expect(decideBackAction({ overlayOpen: true, canGoBack: false })).toBe('close-overlay')
    expect(decideBackAction({ overlayOpen: false, canGoBack: true })).toBe('history-back')
    expect(decideBackAction({ overlayOpen: false, canGoBack: false })).toBe('exit')
  })

  it('runs exactly one side effect per press', () => {
    const deps = { overlayOpen: () => false, closeOverlay: vi.fn(), historyBack: vi.fn(), exitApp: vi.fn() }
    expect(handleBackPress({ canGoBack: true }, deps)).toBe('history-back')
    expect(deps.historyBack).toHaveBeenCalledOnce()
    expect(deps.closeOverlay).not.toHaveBeenCalled()
    expect(deps.exitApp).not.toHaveBeenCalled()
  })

  it('detects open reka-ui overlays but not closed ones', () => {
    document.body.innerHTML = '<div role="dialog" data-state="closed"></div><div role="menu" data-state="closed"></div>'
    expect(hasOpenOverlay()).toBe(false)
    document.body.innerHTML = '<div role="dialog" data-state="open"></div>'
    expect(hasOpenOverlay()).toBe(true)
  })
})

describe('Phase 4 packaging configuration', () => {
  const read = (p: string) => readFileSync(p, 'utf8')
  const conf = JSON.parse(read('src-tauri/tauri.conf.json'))

  it('bundles every desktop format with versioned metadata', () => {
    expect(conf.bundle.active).toBe(true)
    expect(conf.bundle.targets).toBe('all')
    expect(conf.version).toBe(read('VERSION').trim())
    expect(conf.bundle.windows.nsis.installMode).toBe('currentUser')
    expect(conf.bundle.windows.webviewInstallMode.type).toBe('downloadBootstrapper')
    expect(conf.bundle.macOS.minimumSystemVersion).toBeTruthy()
    expect(conf.bundle.linux.rpm.release).toBe('1')
  })

  it('lists icons that exist for every platform', () => {
    for (const icon of conf.bundle.icon as string[]) expect(() => read(`src-tauri/${icon}`)).not.toThrow()
  })

  it('keeps the Android debug build installable next to release', () => {
    expect(conf.bundle.android.debugApplicationIdSuffix).toBe('.debug')
    expect(conf.bundle.android.minSdkVersion).toBeGreaterThanOrEqual(24)
  })

  it('targets Android 17 with optional release signing from outside the repository', () => {
    const gradle = read('src-tauri/gen/android/app/build.gradle.kts')
    expect(gradle).toMatch(/compileSdk = 37/)
    expect(gradle).toMatch(/targetSdk = 37/)
    expect(gradle).toMatch(/applicationId = "dev\.vanam\.cuneva"/)
    expect(gradle).toMatch(/rootProject\.file\("keystore\.properties"\)/)
    expect(gradle).toMatch(/signingConfig = signingConfigs\.getByName\("release"\)/)
    // No literal secrets: passwords are only read from properties or the environment.
    expect(gradle).not.toMatch(/(storePassword|keyPassword)\s*=\s*"/)
    const ignores = read('src-tauri/gen/android/.gitignore')
    expect(ignores).toMatch(/^keystore\.properties$/m)
    expect(read('.gitignore')).toMatch(/^\*\.jks$/m)
  })

  it('resizes the Android view for the soft keyboard', () => {
    expect(read('src-tauri/gen/android/app/src/main/AndroidManifest.xml')).toMatch(/windowSoftInputMode="adjustResize"/)
  })

  // Phase 6 adds local schedule alerts and Phase 7 immediate budget alerts (notify): exactly these
  // notification calls, never the plugin default.
  it('grants the mobile-only capability leaving the app and local alerts only', () => {
    const mobile = JSON.parse(read('src-tauri/capabilities/mobile.json'))
    expect(mobile.platforms).toEqual(['android', 'iOS'])
    expect(mobile.permissions).toEqual([
      'core:app:allow-exit',
      'notification:allow-is-permission-granted',
      'notification:allow-permission-state',
      'notification:allow-request-permission',
      'notification:allow-batch',
      'notification:allow-notify',
      'notification:allow-cancel',
      'notification:allow-create-channel',
      'notification:allow-list-channels',
      'notification:allow-register-listener',
    ])
  })
})
