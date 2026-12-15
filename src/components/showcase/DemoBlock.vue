<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ title: string; description?: string; id?: string }>()
const anchor = computed(() => props.id ?? props.title.toLowerCase().replace(/[^a-z0-9]+/g, '-'))
</script>

<template>
  <section :id="anchor" class="bg-card scroll-mt-20 overflow-hidden rounded-xl border" :aria-labelledby="`${anchor}-title`">
    <header class="border-b px-4 py-3 sm:px-5">
      <h2 :id="`${anchor}-title`" class="font-semibold">
        <a :href="`#${anchor}`" class="hover:underline">{{ title }}</a>
      </h2>
      <p v-if="description" class="text-muted-foreground text-sm">{{ description }}</p>
    </header>
    <div class="grid" :class="$slots.controls ? 'lg:grid-cols-[1fr_16rem]' : ''">
      <div
        class="flex min-w-0 flex-wrap items-center gap-3 bg-[radial-gradient(var(--border)_1px,transparent_1px)] [background-size:16px_16px] p-4 sm:p-6"
      >
        <slot />
      </div>
      <aside v-if="$slots.controls" class="bg-muted/30 space-y-4 border-t p-4 lg:border-t-0 lg:border-l" aria-label="Properties">
        <p class="text-muted-foreground text-xs font-medium tracking-wide uppercase">Properties</p>
        <slot name="controls" />
      </aside>
    </div>
  </section>
</template>
