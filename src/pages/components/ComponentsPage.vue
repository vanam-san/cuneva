<script setup lang="ts">
import { ComponentIcon, LayersIcon, MousePointerClickIcon, PanelsTopLeftIcon, TextCursorInputIcon } from '@lucide/vue'
import { computed, defineAsyncComponent, type Component } from 'vue'
import { RouterLink } from 'vue-router'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'

const props = defineProps<{ slug?: string }>()

const CATEGORIES: { slug: string; title: string; description: string; icon: Component; page: Component; count: number }[] = [
  { slug: 'buttons', title: 'Buttons', description: 'Variants, sizes, icons, loading, disabled and groups.', icon: MousePointerClickIcon, page: defineAsyncComponent(() => import('./ButtonsShowcase.vue')), count: 7 },
  { slug: 'form-controls', title: 'Form Controls', description: 'Inputs, pickers, selection controls, uploads, validation and multi-step forms.', icon: TextCursorInputIcon, page: defineAsyncComponent(() => import('./FormControlsShowcase.vue')), count: 17 },
  { slug: 'display', title: 'Display', description: 'Cards, badges, avatars, progress, skeletons, alerts, empty states and more.', icon: PanelsTopLeftIcon, page: defineAsyncComponent(() => import('./DisplayShowcase.vue')), count: 14 },
  { slug: 'overlays', title: 'Overlays', description: 'Dialogs, drawers, sheets, menus, command palette, toasts and confirmations.', icon: LayersIcon, page: defineAsyncComponent(() => import('./OverlaysShowcase.vue')), count: 9 },
]

const current = computed(() => CATEGORIES.find((c) => c.slug === props.slug))
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader
      :title="current ? current.title : 'UI Components'"
      :description="current?.description ?? 'Reusable shadcn-vue components with live examples and property controls.'"
      :icon="ComponentIcon"
    />

    <Tabs v-if="current" :model-value="current.slug" class="-mx-4 overflow-x-auto px-4 sm:mx-0 sm:px-0">
      <TabsList>
        <TabsTrigger v-for="c in CATEGORIES" :key="c.slug" :value="c.slug" as-child>
          <RouterLink :to="`/components/${c.slug}`">{{ c.title }}</RouterLink>
        </TabsTrigger>
      </TabsList>
    </Tabs>

    <component :is="current.page" v-if="current" :key="current.slug" />

    <div v-else class="grid gap-4 sm:grid-cols-2">
      <RouterLink
        v-for="c in CATEGORIES"
        :key="c.slug"
        :to="`/components/${c.slug}`"
        class="group bg-card hover:border-primary/40 focus-visible:ring-ring/50 flex gap-4 rounded-xl border p-5 transition-colors outline-none focus-visible:ring-[3px]"
      >
        <span class="bg-primary/10 text-primary grid size-11 shrink-0 place-items-center rounded-lg"><component :is="c.icon" class="size-5" /></span>
        <span class="space-y-1">
          <span class="block font-semibold">{{ c.title }}</span>
          <span class="text-muted-foreground block text-sm">{{ c.description }}</span>
          <span class="text-muted-foreground block pt-1 text-xs">{{ c.count }} demonstrations</span>
        </span>
      </RouterLink>
    </div>
  </div>
</template>
