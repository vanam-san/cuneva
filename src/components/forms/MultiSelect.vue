<script setup lang="ts">
import { CheckIcon, ChevronsUpDownIcon, XIcon } from '@lucide/vue'
import { computed, ref } from 'vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from '@/components/ui/command'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import type { Option } from '@/types/forms'

const props = withDefaults(defineProps<{ options: Option[]; placeholder?: string; max?: number; id?: string }>(), {
  placeholder: 'Select options',
})
const model = defineModel<string[]>({ default: () => [] })
const open = ref(false)
const selected = computed(() => props.options.filter((o) => model.value.includes(o.value)))

function toggle(value: string) {
  if (model.value.includes(value)) model.value = model.value.filter((v) => v !== value)
  else if (!props.max || model.value.length < props.max) model.value = [...model.value, value]
}
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <Button :id="id" variant="outline" role="combobox" :aria-expanded="open" class="h-auto min-h-9 w-full justify-between px-2 font-normal">
        <span class="flex flex-wrap gap-1">
          <span v-if="!selected.length" class="text-muted-foreground px-1">{{ placeholder }}</span>
          <Badge v-for="o in selected" :key="o.value" variant="secondary" class="gap-1 pr-1">
            {{ o.label }}
            <span
              role="button"
              tabindex="-1"
              class="hover:bg-muted-foreground/20 rounded-sm"
              :aria-label="`Remove ${o.label}`"
              @click.stop="toggle(o.value)"
            >
              <XIcon class="size-3" />
            </span>
          </Badge>
        </span>
        <ChevronsUpDownIcon class="text-muted-foreground size-4 shrink-0" />
      </Button>
    </PopoverTrigger>
    <PopoverContent class="w-(--reka-popover-trigger-width) p-0" align="start">
      <Command>
        <CommandInput placeholder="Search…" />
        <CommandList aria-label="Options">
          <CommandEmpty>No options found.</CommandEmpty>
          <CommandGroup>
            <CommandItem v-for="o in options" :key="o.value" :value="o.label" @select="toggle(o.value)">
              <CheckIcon class="size-4" :class="model.includes(o.value) ? 'opacity-100' : 'opacity-0'" />
              {{ o.label }}
            </CommandItem>
          </CommandGroup>
        </CommandList>
      </Command>
      <p v-if="max" class="text-muted-foreground border-t px-3 py-2 text-xs">{{ model.length }} / {{ max }} selected</p>
    </PopoverContent>
  </Popover>
</template>
