<script setup lang="ts">
import { EllipsisIcon } from '@lucide/vue'
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import { NAV_SECTIONS } from '@/config/navigation'
import { useActiveSection } from '@/composables/useActiveSection'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const { section: active } = useActiveSection()
const primary = NAV_SECTIONS.filter((s) => s.mobilePrimary)
const moreActive = computed(() => !!active.value && !active.value.mobilePrimary)
</script>

<template>
  <nav class="bg-background/95 fixed inset-x-0 bottom-0 z-30 border-t backdrop-blur pb-safe" aria-label="Primary">
    <ul class="mx-auto grid max-w-lg" :style="{ gridTemplateColumns: `repeat(${primary.length + 1}, minmax(0, 1fr))` }">
      <li v-for="item in primary" :key="item.id">
        <RouterLink
          :to="item.path"
          class="flex h-16 flex-col items-center justify-center gap-1 text-[10.5px] font-medium tracking-tight transition-colors"
          :class="active?.id === item.id ? 'text-primary' : 'text-muted-foreground'"
          :aria-current="active?.id === item.id ? 'page' : undefined"
        >
          <component :is="item.icon" class="size-5" aria-hidden="true" />
          <span class="max-w-full truncate">{{ item.title }}</span>
        </RouterLink>
      </li>
      <li>
        <button
          type="button"
          class="flex h-16 w-full flex-col items-center justify-center gap-1 text-[10.5px] font-medium tracking-tight"
          :class="moreActive ? 'text-primary' : 'text-muted-foreground'"
          aria-haspopup="dialog"
          @click="ui.mobileDrawerOpen = true"
        >
          <EllipsisIcon class="size-5" aria-hidden="true" />
          More
        </button>
      </li>
    </ul>
  </nav>
</template>
