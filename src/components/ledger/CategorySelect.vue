<script setup lang="ts">
import { computed } from 'vue'
import { NativeSelect, NativeSelectOptGroup, NativeSelectOption } from '@/components/ui/native-select'
import type { CategoryKind } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

/**
 * Category picker grouped by category group. With `kind`, groups of that kind come first;
 * hidden categories are listed only when already chosen. The value is a category id or ''.
 */
const props = defineProps<{ modelValue: string; kind?: CategoryKind; noneLabel?: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const ledger = useLedgerStore()

const groups = computed(() =>
  [...ledger.groups]
    .filter((g) => !g.hidden || g.categories.some((c) => c.id === props.modelValue))
    .sort((a, b) => (props.kind ? Number(b.kind === props.kind) - Number(a.kind === props.kind) : 0))
    .map((g) => ({ ...g, categories: g.categories.filter((c) => !c.hidden || c.id === props.modelValue) }))
    .filter((g) => g.categories.length),
)
</script>

<template>
  <NativeSelect
    :model-value="modelValue"
    class="w-full"
    @update:model-value="(v) => emit('update:modelValue', String(v ?? ''))"
  >
    <NativeSelectOption value="">{{ noneLabel ?? 'No category' }}</NativeSelectOption>
    <NativeSelectOptGroup v-for="g in groups" :key="g.id" :label="g.name">
      <NativeSelectOption v-for="c in g.categories" :key="c.id" :value="c.id">{{ c.name }}</NativeSelectOption>
    </NativeSelectOptGroup>
  </NativeSelect>
</template>
