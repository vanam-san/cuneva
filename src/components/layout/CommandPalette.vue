<script setup lang="ts">
import { CornerDownLeftIcon, MonitorIcon, MoonIcon, PaletteIcon, SunIcon } from '@lucide/vue'
import { useEventListener } from '@vueuse/core'
import { useRouter } from 'vue-router'
import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
} from '@/components/ui/command'
import { NAV_GROUPS, childPath } from '@/config/navigation'
import type { ThemeMode } from '@/config/appearance'
import { useAppearanceStore } from '@/stores/appearance'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const router = useRouter()
const appearance = useAppearanceStore()

useEventListener(window, 'keydown', (event: KeyboardEvent) => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault()
    ui.commandPaletteOpen = !ui.commandPaletteOpen
  }
})

function go(path: string) {
  ui.commandPaletteOpen = false
  void router.push(path)
}

function theme(mode: ThemeMode) {
  appearance.setMode(mode)
  ui.commandPaletteOpen = false
}

const themeActions = [
  { mode: 'light', label: 'Switch to light theme', icon: SunIcon },
  { mode: 'dark', label: 'Switch to dark theme', icon: MoonIcon },
  { mode: 'system', label: 'Use system theme', icon: MonitorIcon },
] as const
</script>

<template>
  <CommandDialog
    v-model:open="ui.commandPaletteOpen"
    title="Command palette"
    description="Search pages and run actions"
  >
    <CommandInput placeholder="Search pages, components and actions…" />
    <CommandList class="scrollbar-thin max-h-[min(26rem,60vh)]" aria-label="Search results">
      <CommandEmpty>No results found.</CommandEmpty>
      <template v-for="group in NAV_GROUPS" :key="group.id">
        <CommandGroup :heading="group.title">
          <template v-for="section in group.sections" :key="section.id">
            <CommandItem :value="`${section.title} ${section.features.join(' ')}`" @select="go(section.path)">
              <component :is="section.icon" class="size-4" />
              {{ section.title }}
            </CommandItem>
            <CommandItem
              v-for="child in section.children ?? []"
              :key="`${section.id}-${child.slug}`"
              :value="`${section.title} ${child.title}`"
              @select="go(childPath(section, child.slug))"
            >
              <CornerDownLeftIcon class="text-muted-foreground size-4" />
              <span class="text-muted-foreground">{{ section.title }} /</span>
              {{ child.title }}
            </CommandItem>
          </template>
        </CommandGroup>
      </template>
      <CommandSeparator decorative />
      <CommandGroup heading="Appearance">
        <CommandItem v-for="t in themeActions" :key="t.mode" :value="t.label" @select="theme(t.mode)">
          <component :is="t.icon" class="size-4" />
          {{ t.label }}
        </CommandItem>
        <CommandItem value="Customize appearance accent radius" @select="go('/settings/appearance')">
          <PaletteIcon class="size-4" />
          Customize appearance…
        </CommandItem>
      </CommandGroup>
    </CommandList>
  </CommandDialog>
</template>
