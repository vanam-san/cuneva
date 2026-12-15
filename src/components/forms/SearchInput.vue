<script setup lang="ts">
import { SearchIcon, XIcon } from '@lucide/vue'
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupInput } from '@/components/ui/input-group'

defineOptions({ inheritAttrs: false })
withDefaults(defineProps<{ placeholder?: string }>(), { placeholder: 'Search…' })
const model = defineModel<string>({ default: '' })
</script>

<template>
  <InputGroup>
    <InputGroupAddon><SearchIcon /></InputGroupAddon>
    <InputGroupInput v-model="model" v-bind="$attrs" type="search" :placeholder="placeholder" class="[&::-webkit-search-cancel-button]:hidden" />
    <InputGroupAddon v-if="model" align="inline-end">
      <InputGroupButton size="icon-xs" aria-label="Clear search" @click="model = ''"><XIcon /></InputGroupButton>
    </InputGroupAddon>
  </InputGroup>
</template>
