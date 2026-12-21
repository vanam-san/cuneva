<script setup lang="ts">
import type { HTMLAttributes } from "vue"
import { SelectGroup, SelectLabel } from "@/components/ui/select"

const props = defineProps<{ label?: string, class?: HTMLAttributes["class"] }>()
</script>

<template>
  <SelectGroup data-slot="native-select-optgroup" :class="props.class">
    <SelectLabel v-if="label">{{ label }}</SelectLabel>
    <slot />
  </SelectGroup>
</template>
