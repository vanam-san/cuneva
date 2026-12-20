import { existsSync, readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { planForBoot, type PlannedAlert } from '@/services/alerts'

// Vitest runs from the project root.
const read = (p: string) => readFileSync(p, 'utf8')
const ANDROID = 'src-tauri/gen/android/app/src'

describe('Android manifest (Phase 8)', () => {
  const main = read(`${ANDROID}/main/AndroidManifest.xml`)
  const release = read(`${ANDROID}/release/AndroidManifest.xml`)

  it('turns off Android backup and device transfer', () => {
    expect(main).toMatch(/android:allowBackup="false"/)
    expect(main).toMatch(/android:fullBackupContent="false"/)
    expect(main).toMatch(/android:dataExtractionRules="@xml\/data_extraction_rules"/)
    const rules = read(`${ANDROID}/main/res/xml/data_extraction_rules.xml`)
    for (const section of ['cloud-backup', 'device-transfer']) {
      const body = rules.split(`<${section}>`)[1]!.split(`</${section}>`)[0]!
      for (const domain of ['root', 'file', 'database', 'sharedpref', 'external']) {
        expect(body).toContain(`<exclude domain="${domain}" path="." />`)
      }
      expect(body).not.toContain('<include')
    }
  })

  it('removes the network permissions from release builds only', () => {
    expect(release).toMatch(/android\.permission\.INTERNET" tools:node="remove"/)
    expect(release).toMatch(/android\.permission\.ACCESS_LOCAL_NETWORK" tools:node="remove"/)
    expect(release).not.toMatch(/<application/)
  })

  it('is a phone and tablet app, not an Android TV app', () => {
    expect(main).not.toMatch(/leanback|LEANBACK_LAUNCHER/)
  })

  it('registers the boot receiver for restarts and the alert receiver, neither exported', () => {
    expect(main).toMatch(/android\.permission\.RECEIVE_BOOT_COMPLETED/)
    expect(main).toMatch(/<receiver\s+android:name="\.BootReceiver"\s+android:exported="false">\s*<intent-filter>\s*<action android:name="android\.intent\.action\.BOOT_COMPLETED" \/>/)
    expect(main).toMatch(/<receiver\s+android:name="\.AlertReceiver"\s+android:exported="false" \/>/)
    expect(main).not.toMatch(/SCHEDULE_EXACT_ALARM|USE_EXACT_ALARM/)
  })
})

describe('boot receiver (Phase 8)', () => {
  const kotlin = `${ANDROID}/main/java/dev/vanam/cuneva`
  const boot = read(`${kotlin}/BootReceiver.kt`)
  const alert = read(`${kotlin}/AlertReceiver.kt`)

  it('reads the plan the Rust command writes, from the app data folder', () => {
    expect(boot).toContain('const val FILE_NAME = "alerts-plan.json"')
    expect(read('src-tauri/src/services/alert_plan.rs')).toContain('pub const PLAN_FILE_NAME: &str = "alerts-plan.json"')
    expect(boot).toContain('File(context.dataDir, FILE_NAME)')
    for (const key of ['"generation"', '"alerts"', '"id"', '"channelId"', '"at"', '"title"', '"body"']) expect(boot).toContain(key)
  })

  it('sets inexact alarms allowed while idle, for future alerts only', () => {
    expect(boot).toContain('setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP')
    expect(boot).not.toMatch(/setExact/)
    expect(boot).toContain('if (alert.at <= now) continue')
    expect(boot).toContain('PendingIntent.FLAG_IMMUTABLE')
  })

  it('shows an alert only while its plan is still the saved one, privately', () => {
    expect(alert).toContain('if (plan.generation != generation) return')
    expect(alert).toContain('NotificationCompat.VISIBILITY_PRIVATE')
    expect(alert).toContain('Manifest.permission.POST_NOTIFICATIONS')
  })

  it('saves alert times as milliseconds since 1970', () => {
    const at = new Date(Date.UTC(2027, 0, 5, 3, 30))
    const alerts: PlannedAlert[] = [{ id: 1_000_123, channelId: 'bills-due', at, title: 'A bill is due tomorrow', body: 'Open Cuneva to see them.' }]
    expect(planForBoot(alerts)).toEqual([{ id: 1_000_123, channelId: 'bills-due', at: at.getTime(), title: 'A bill is due tomorrow', body: 'Open Cuneva to see them.' }])
  })
})

describe('commands added in Phase 8', () => {
  const caps = JSON.parse(read('src-tauri/capabilities/default.json')).permissions as string[]

  it('grants the alert plan and report export commands and nothing desktop-only', () => {
    expect(caps).toContain('allow-alerts-save-plan')
    expect(caps).toContain('allow-report-export')
    expect(existsSync('src-tauri/capabilities/desktop.json')).toBe(false)
  })
})

describe('Android build helper (Phase 8)', () => {
  const pkg = JSON.parse(read('package.json'))
  const helper = read('scripts/build-android.ts')

  it('builds the release APK and AAB for arm64 and a debug APK for the emulator', () => {
    expect(pkg.scripts['build:android']).toBe('bun scripts/build-android.ts')
    expect(pkg.scripts['build:android:debug']).toBe('bun scripts/build-android.ts --debug')
    expect(helper).toContain("['--apk', '--aab', '--target', 'aarch64']")
    expect(helper).toContain("['--debug', '--apk', '--target', 'x86_64']")
    expect(helper).toContain('--require apk:arm64-v8a,aab:arm64-v8a')
  })

  it('has no desktop scripts, Windows image or WebDriver harness left', () => {
    for (const gone of ['smoke:native', 'a11y:check']) expect(pkg.scripts).not.toHaveProperty(gone)
    for (const file of ['scripts/smoke-native.ts', 'scripts/a11y-check.ts', 'scripts/lib/tauri-webdriver.ts', 'docker/windows-cross.Dockerfile']) {
      expect(existsSync(file)).toBe(false)
    }
    expect(read('compose.yaml')).not.toMatch(/windows|xwin/i)
    expect(read('scripts/docker.ps1')).not.toMatch(/\$Windows|windows-cross/)
    expect(read('docker/toolchain.Dockerfile')).not.toMatch(/tauri-driver|webkit2gtk-driver|xvfb/)
  })
})
