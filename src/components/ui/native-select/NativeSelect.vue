<script setup lang="ts">
import type { AcceptableValue } from "reka-ui"
import type { HTMLAttributes } from "vue"
import { ChevronDownIcon } from "@lucide/vue"
import { cn } from "cn"
import { SelectIcon, SelectRoot, SelectTrigger, SelectValue } from "reka-ui"
import { computed, ref } from "vue"
import { SelectContent } from "@/components/ui/select"
import { edgePadding, fromItemValue, toItemValue } from "./context"

/**
 * A drop-down drawn by the app instead of the system picker, so on Android it opens as a short,
 * scrollable list under the field rather than a full-screen dialog. It keeps the API of the
 * native `<select>` it replaced: `v-model`, `disabled`, `@change`, and `id` / `aria-*` / `class`
 * on the field. Options are `NativeSelectOption`, groups `NativeSelectOptGroup`.
 */
defineOptions({
  inheritAttrs: false,
})

const props = defineProps<{
  modelValue?: AcceptableValue
  disabled?: boolean
  required?: boolean
  name?: string
  class?: HTMLAttributes["class"]
}>()

const emit = defineEmits<{
  "update:modelValue": [value: AcceptableValue]
  change: [value: AcceptableValue]
}>()

const value = computed(() => (props.modelValue === undefined || props.modelValue === null ? undefined : toItemValue(props.modelValue)))

/** Measured when the list opens, so it keeps clear of the status and gesture bars. */
const padding = ref(edgePadding())

function choose(next: AcceptableValue) {
  const out = fromItemValue(next)
  if (out === props.modelValue) return
  emit("update:modelValue", out)
  emit("change", out)
}
</script>

<template>
  <SelectRoot
    :model-value="value"
    :disabled="disabled"
    :required="required"
    :name="name"
    @update:model-value="(v) => choose(v as AcceptableValue)"
    @update:open="(open) => open && (padding = edgePadding())"
  >
    <SelectTrigger
      v-bind="$attrs"
      data-slot="native-select"
      :class="cn(
        'border-input data-[placeholder]:text-muted-foreground dark:bg-input/30 dark:hover:bg-input/50 flex h-9 w-full min-w-0 items-center justify-between gap-2 rounded-md border bg-transparent px-3 py-2 text-left text-sm shadow-xs transition-[color,box-shadow] outline-none disabled:cursor-not-allowed disabled:opacity-50',
        'focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-3',
        'aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive',
        props.class,
      )"
    >
      <SelectValue class="min-w-0 truncate" />
      <SelectIcon as-child>
        <ChevronDownIcon class="text-muted-foreground size-4 shrink-0 opacity-50" aria-hidden="true" />
      </SelectIcon>
    </SelectTrigger>
    <SelectContent
      data-slot="native-select-list"
      :side-offset="4"
      :collision-padding="padding"
      class="max-h-[min(20rem,var(--reka-select-content-available-height))] max-w-[calc(100vw-1rem)]"
    >
      <slot />
    </SelectContent>
  </SelectRoot>
</template>
