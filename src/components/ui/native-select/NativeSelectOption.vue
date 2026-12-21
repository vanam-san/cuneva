<script setup lang="ts">
import type { AcceptableValue } from "reka-ui"
import type { HTMLAttributes } from "vue"
import { computed } from "vue"
import { SelectItem } from "@/components/ui/select"
import { toItemValue } from "./context"

const props = defineProps<{ value: AcceptableValue, disabled?: boolean, class?: HTMLAttributes["class"] }>()

const itemValue = computed(() => toItemValue(props.value) as Exclude<AcceptableValue, null>)
</script>

<template>
  <SelectItem data-slot="native-select-option" :value="itemValue" :disabled="disabled" :class="props.class">
    <slot />
  </SelectItem>
</template>
