<script setup lang="ts">
import type { HTMLAttributes } from "vue"
import { cn } from "cn"

const props = defineProps<{
  class?: HTMLAttributes["class"]
}>()
</script>

<template>
  <!-- Project change: focusable so keyboard users can scroll a table that overflows (narrow screens). -->
  <div data-slot="table-container" tabindex="0" class="focus-visible:ring-ring/50 relative w-full overflow-auto rounded-[inherit] outline-none focus-visible:ring-[3px]">
    <table data-slot="table" :class="cn('w-full caption-bottom text-sm', props.class)">
      <slot />
    </table>
  </div>
</template>
