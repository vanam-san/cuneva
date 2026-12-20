/**
 * The routes the emulator check opens (`scripts/emulator-check.ts`). Kept apart from the script so
 * the unit tests can check the list covers every route without loading the adb helpers.
 */
import { NAV_SECTIONS } from '../../src/config/navigation'

/** Sections with a `/<section>/:id` record page; a well-formed id no record has. */
const DETAIL_SECTIONS = ['accounts']
const MISSING_RECORD = '00000000-0000-7000-8000-000000000000'

/** The access screens, scanned at phone size around the setup step (they need a locked app). */
export const ACCESS_ROUTES = ['/setup', '/unlock']

/** Every route of the app shown once it is unlocked. */
export function allRoutes(): string[] {
  const routes: string[] = []
  for (const s of NAV_SECTIONS) {
    if (s.id !== 'settings') routes.push(s.path)
    for (const c of s.children ?? []) routes.push(`${s.path === '/' ? '' : s.path}/${c.slug}`)
    if (DETAIL_SECTIONS.includes(s.id)) routes.push(`${s.path}/${MISSING_RECORD}`)
  }
  routes.push('/this-page-does-not-exist')
  return routes
}
