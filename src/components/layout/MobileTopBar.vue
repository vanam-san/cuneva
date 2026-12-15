<script setup lang="ts">
import { MenuIcon, SearchIcon } from '@lucide/vue'
import { computed } from 'vue'
import { Button } from '@/components/ui/button'
import { useActiveSection } from '@/composables/useActiveSection'
import { useUiStore } from '@/stores/ui'
import NotificationCenter from './NotificationCenter.vue'
import ThemeSwitcher from './ThemeSwitcher.vue'

const ui = useUiStore()
const { section, slug } = useActiveSection()

const title = computed(() => {
  const child = slug.value ? section.value?.children?.find((c) => c.slug === slug.value) : undefined
  return child?.title ?? section.value?.title ?? 'UI Template'
})
const subtitle = computed(() => (slug.value ? section.value?.title : undefined))
</script>

<template>
  <header class="bg-background/85 sticky top-0 z-20 border-b backdrop-blur pt-safe">
    <div class="flex h-14 items-center gap-1 px-2">
      <Button variant="ghost" size="icon" class="size-11" aria-label="Open navigation menu" @click="ui.mobileDrawerOpen = true">
        <MenuIcon class="size-5" />
      </Button>
      <div class="min-w-0 flex-1 px-1">
        <p v-if="subtitle" class="text-muted-foreground truncate text-[11px] leading-tight">{{ subtitle }}</p>
        <h1 class="truncate text-base leading-tight font-semibold">{{ title }}</h1>
      </div>
      <Button variant="ghost" size="icon" class="size-11" aria-label="Search" @click="ui.commandPaletteOpen = true">
        <SearchIcon class="size-5" />
      </Button>
      <NotificationCenter />
      <ThemeSwitcher />
    </div>
  </header>
</template>
