<script setup lang="ts">
import type { DateValue } from '@internationalized/date'
import { CalendarIcon } from '@lucide/vue'
import { computed, ref } from 'vue'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { fromDateValue, toCalendarDate } from '@/lib/dates'
import { formatDate } from '@/lib/format'

const props = withDefaults(defineProps<{ placeholder?: string; disabled?: boolean; id?: string; invalid?: boolean }>(), {
  placeholder: 'Pick a date',
})
const model = defineModel<Date | undefined>()
const open = ref(false)
const value = computed(() => (model.value ? toCalendarDate(model.value) : undefined))

function select(v: DateValue | undefined) {
  model.value = v ? fromDateValue(v) : undefined
  open.value = false
}
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <Button
        :id="props.id"
        variant="outline"
        :disabled="disabled"
        :aria-invalid="invalid || undefined"
        class="w-full justify-start font-normal"
        :class="!model && 'text-muted-foreground'"
      >
        <CalendarIcon class="size-4" />
        {{ model ? formatDate(model) : placeholder }}
      </Button>
    </PopoverTrigger>
    <PopoverContent class="w-auto p-0" align="start">
      <Calendar :model-value="value" initial-focus layout="month-and-year" @update:model-value="select" />
    </PopoverContent>
  </Popover>
</template>
