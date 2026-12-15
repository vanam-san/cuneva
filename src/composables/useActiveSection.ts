import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { findSection } from '@/config/navigation'

/** The navigation section and child slug matching the current route. */
export function useActiveSection() {
  const route = useRoute()
  const section = computed(() => (route.meta.sectionId ? findSection(route.meta.sectionId) : undefined))
  const slug = computed(() => (typeof route.params.slug === 'string' ? route.params.slug : undefined))
  return { section, slug }
}
