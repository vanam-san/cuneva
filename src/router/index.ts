import { createRouter, createWebHistory } from 'vue-router'
import { accessRedirect, useAccessStore } from '@/stores/access'
import { useSettingsStore } from '@/stores/settings'
import { buildRoutes } from './routes'

export const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  routes: buildRoutes(),
})

router.afterEach((to) => {
  document.title = to.meta.title ? `${to.meta.title} · Cuneva` : 'Cuneva'
  // Layouts scroll an inner <main> element rather than the window.
  document.getElementById('main-content')?.scrollTo({ top: 0 })
})

// App lock: send every navigation to setup or unlock until the app is open.
router.beforeEach((to) => {
  const target = accessRedirect(useAccessStore().status, to.path)
  return target && target !== to.path ? target : true
})

// Honour Settings → General → Start page on the first navigation only.
let firstNavigation = true
router.beforeEach((to) => {
  if (!firstNavigation) return
  firstNavigation = false
  if (to.path !== '/') return
  const start = useSettingsStore().settings.startPage
  if (start && start !== '/') return start
})
