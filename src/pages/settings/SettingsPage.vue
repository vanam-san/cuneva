<script setup lang="ts">
import { SettingsIcon } from '@lucide/vue'
import { computed, type Component } from 'vue'
import { RouterLink } from 'vue-router'
import PageHeader from '@/components/shared/PageHeader.vue'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'
import { findSection, childPath } from '@/config/navigation'
import { useActiveSection } from '@/composables/useActiveSection'
import type { DeliveryPhase } from '@/types/navigation'
import AboutSettings from './AboutSettings.vue'
import AppearanceSettings from './AppearanceSettings.vue'
import DatabaseSettings from './DatabaseSettings.vue'
import DeveloperSettings from './DeveloperSettings.vue'
import GeneralSettings from './GeneralSettings.vue'
import LanguageSettings from './LanguageSettings.vue'
import NotificationSettings from './NotificationSettings.vue'
import StorageSettings from './StorageSettings.vue'

const settings = findSection('settings')!
const { slug } = useActiveSection()
const current = computed(() => settings.children?.find((c) => c.slug === slug.value))

const implemented: Record<string, { component: Component; props?: Record<string, unknown> }> = {
  general: { component: GeneralSettings },
  appearance: { component: AppearanceSettings },
  notifications: { component: NotificationSettings },
  language: { component: LanguageSettings },
  about: { component: AboutSettings, props: { variant: 'about' } },
  updates: { component: AboutSettings, props: { variant: 'updates' } },
  database: { component: DatabaseSettings },
  storage: { component: StorageSettings },
  developer: { component: DeveloperSettings },
}
const pendingPhase: Record<string, DeliveryPhase> = {}
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Settings" description="Preferences are stored locally on this device." :icon="SettingsIcon" />

    <div class="flex flex-col gap-6 md:flex-row">
      <nav aria-label="Settings sections" class="md:w-48 md:shrink-0">
        <ul class="scrollbar-thin -mx-4 flex gap-1 overflow-x-auto px-4 pb-1 md:mx-0 md:flex-col md:overflow-visible md:px-0">
          <li v-for="item in settings.children" :key="item.slug" class="shrink-0">
            <RouterLink
              :to="childPath(settings, item.slug)"
              class="flex h-9 items-center rounded-md px-3 text-sm whitespace-nowrap transition-colors"
              :class="slug === item.slug ? 'bg-accent text-accent-foreground font-medium' : 'text-muted-foreground hover:bg-muted hover:text-foreground'"
              :aria-current="slug === item.slug ? 'page' : undefined"
            >
              {{ item.title }}
            </RouterLink>
          </li>
        </ul>
      </nav>

      <div class="min-w-0 flex-1">
        <component
          :is="implemented[current.slug]!.component"
          v-if="current && implemented[current.slug]"
          v-bind="implemented[current.slug]!.props"
        />
        <div v-else-if="current" class="space-y-4">
          <h2 class="text-lg font-semibold">{{ current.title }}</h2>
          <PhaseNotice :phase="pendingPhase[current.slug] ?? 2" :feature="`${current.title} settings`" />
        </div>
      </div>
    </div>
  </div>
</template>
