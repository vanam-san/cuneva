<script setup lang="ts">
import { SearchIcon } from '@lucide/vue'
import { Kbd } from '@/components/ui/kbd'
import { Separator } from '@/components/ui/separator'
import { SidebarTrigger } from '@/components/ui/sidebar'
import { useUiStore } from '@/stores/ui'
import AppBreadcrumbs from './AppBreadcrumbs.vue'
import NotificationCenter from './NotificationCenter.vue'
import ThemeSwitcher from './ThemeSwitcher.vue'
import UserMenu from './UserMenu.vue'

const ui = useUiStore()
</script>

<template>
  <header
    class="bg-background/80 sticky top-0 z-20 flex h-14 shrink-0 items-center gap-2 border-b px-3 backdrop-blur supports-[backdrop-filter]:bg-background/70"
  >
    <SidebarTrigger aria-label="Toggle sidebar" />
    <Separator orientation="vertical" class="mx-1 data-[orientation=vertical]:h-5" />
    <AppBreadcrumbs class="min-w-0" />

    <div class="ml-auto flex items-center gap-1">
      <button
        type="button"
        class="text-muted-foreground hover:bg-muted/60 focus-visible:ring-ring/50 mr-1 hidden h-9 w-56 items-center gap-2 rounded-md border px-3 text-sm transition-colors outline-none focus-visible:ring-[3px] lg:flex"
        @click="ui.commandPaletteOpen = true"
      >
        <SearchIcon class="size-4" />
        <span>Search…</span>
        <Kbd class="ml-auto">Ctrl K</Kbd>
      </button>
      <button
        type="button"
        class="hover:bg-accent grid size-9 place-items-center rounded-md lg:hidden"
        aria-label="Open command palette"
        @click="ui.commandPaletteOpen = true"
      >
        <SearchIcon class="size-[1.1rem]" />
      </button>
      <NotificationCenter />
      <ThemeSwitcher />
      <UserMenu />
    </div>
  </header>
</template>
