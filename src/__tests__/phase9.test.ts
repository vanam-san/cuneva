// Phase 9: no placeholder pages left, and pages that read the ledger say when it fails to load.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, type Component } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { findSection, NAV_SECTIONS } from '@/config/navigation'
import { SECTION_PAGES } from '@/router/pages'
import { useLedgerStore } from '@/stores/ledger'

const root = join(__dirname, '..', '..')
const read = (rel: string) => readFileSync(join(root, rel), 'utf8')

function vueFiles(dir: string): string[] {
  return readdirSync(join(root, dir)).flatMap((name) => {
    const rel = `${dir}/${name}`
    return statSync(join(root, rel)).isDirectory() ? vueFiles(rel) : rel.endsWith('.vue') ? [rel] : []
  })
}

describe('no placeholder pages in v1.0', () => {
  it('gives every section its own page', () => {
    for (const s of NAV_SECTIONS) expect(SECTION_PAGES[s.id], s.id).toBeDefined()
  })

  it('implements every settings page, Data included', () => {
    const page = read('src/pages/settings/SettingsPage.vue')
    for (const c of findSection('settings')!.children ?? []) expect(page, c.slug).toMatch(new RegExp(`\\n  ${c.slug}: \\{ component: `))
    expect(page).not.toContain('PhaseNotice')
  })

  it('shows no "Coming in Phase" notice or phase number in a page or component a user sees', () => {
    const files = [...vueFiles('src/pages'), ...vueFiles('src/components')].filter(
      (f) => !f.endsWith('SectionPage.vue') && !f.endsWith('PhaseNotice.vue'),
    )
    for (const f of files) {
      const template = read(f).split('<template>').slice(1).join('<template>')
      expect(template, f).not.toMatch(/PhaseNotice|\(Phase \d\)|Coming in Phase/)
    }
    // Reads every .vue file: slow when the checkout is on a mounted drive (WSL, Docker).
  }, 30_000)

  it('says where the data is and how to erase it on the Data page', () => {
    const page = read('src/pages/settings/DataSettings.vue')
    expect(page).toContain('to: \'/backup\'')
    expect(page).toContain('to: \'/import\'')
    expect(page).toContain('Clear storage')
  })
})

describe('Android activity', () => {
  it('handles display-size and font-size changes itself, so the app is not locked 30 s later', () => {
    // A recreated activity leaves the old, hidden page running; its background-lock timer fired
    // on the emulator after `wm density`. Rotation and screen size were already handled.
    const manifest = read('src-tauri/gen/android/app/src/main/AndroidManifest.xml')
    const changes = manifest.match(/android:configChanges="([^"]+)"/)?.[1].split('|') ?? []
    for (const c of ['orientation', 'screenSize', 'smallestScreenSize', 'screenLayout', 'uiMode', 'density', 'fontScale']) {
      expect(changes, c).toContain(c)
    }
  })
})

describe('ledger pages show a load error', () => {
  beforeEach(() => setActivePinia(createPinia()))

  async function mountFailing(load: () => Promise<{ default: Component }>, props: Record<string, unknown> = {}) {
    const ledger = useLedgerStore()
    ledger.load = vi.fn(async () => {})
    ledger.error = 'The database could not be opened.'
    const page = (await load()).default
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [{ path: '/:p(.*)*', component: defineComponent({ render: () => h('div') }) }],
    })
    const wrapper = mount(page, { props, global: { plugins: [router] } })
    await flushPromises()
    return { wrapper, ledger }
  }

  it.each([
    ['Categories', () => import('@/pages/categories/CategoriesPage.vue'), {}],
    ['Payees', () => import('@/pages/payees/PayeesPage.vue'), {}],
    ['The account', () => import('@/pages/accounts/AccountDetailPage.vue'), { id: 'acc-1' }],
  ] as const)('%s page', async (title, load, props) => {
    const { wrapper, ledger } = await mountFailing(load, props)
    const error = wrapper.find('[data-testid="load-error"]')
    expect(error.exists()).toBe(true)
    expect(error.text()).toContain(`${title} could not be loaded`)
    expect(error.text()).toContain('The database could not be opened.')
    expect(wrapper.find('[role="status"]').exists()).toBe(false)
    await error.find('button').trigger('click')
    expect(ledger.load).toHaveBeenCalledWith(true)
  })
})
