<script setup lang="ts">
defineProps<{ items: string[] }>()
const slug = (t: string) => t.toLowerCase().replace(/[^a-z0-9]+/g, '-')
</script>

<template>
  <nav aria-label="On this page" class="flex flex-wrap gap-1.5">
    <a
      v-for="item in items"
      :key="item"
      :href="`#${slug(item)}`"
      class="bg-muted hover:bg-accent text-muted-foreground hover:text-foreground rounded-full px-2.5 py-1 text-xs transition-colors"
    >
      {{ item }}
    </a>
  </nav>
</template>
