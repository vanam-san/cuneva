import { useMediaQuery } from '@vueuse/core'
import { computed } from 'vue'

/** Platform the bundle was built for by the Tauri CLI; undefined in a plain browser build. */
export const BUILD_PLATFORM = import.meta.env.TAURI_ENV_PLATFORM

/** True when running inside a Tauri webview (desktop or mobile). */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export const IS_MOBILE_BUILD = BUILD_PLATFORM === 'android' || BUILD_PLATFORM === 'ios'

/** Below this width the mobile layout is used even on desktop (e.g. a narrow window). */
export const MOBILE_LAYOUT_QUERY = '(max-width: 767.98px)'

export function useAdaptiveLayout() {
  const narrow = useMediaQuery(MOBILE_LAYOUT_QUERY)
  const layout = computed<'mobile' | 'desktop'>(() => (IS_MOBILE_BUILD || narrow.value ? 'mobile' : 'desktop'))
  return { layout, isMobile: computed(() => layout.value === 'mobile') }
}
