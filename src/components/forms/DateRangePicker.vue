<script setup lang="ts">
import { CalendarRangeIcon } from '@lucide/vue'
import type { DateRange as RekaRange } from 'reka-ui'
import { computed, ref } from 'vue'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { RangeCalendar } from '@/components/ui/range-calendar'
import { fromDateValue, toCalendarDate, type DateRangeValue } from '@/lib/dates'
import { formatDate } from '@/lib/format'

withDefaults(defineProps<{ placeholder?: string; disabled?: boolean }>(), { placeholder: 'Pick a date range' })
const model = defineModel<DateRangeValue>({ default: () => ({}) })
const open = ref(false)
const value = computed<RekaRange>(() => ({
  start: model.value.start ? toCalendarDate(model.value.start) : undefined,
  end: model.value.end ? toCalendarDate(model.value.end) : undefined,
}))

function update(v: RekaRange) {
  model.value = { start: v.start ? fromDateValue(v.start) : undefined, end: v.end ? fromDateValue(v.end) : undefined }
  if (v.start && v.end) open.value = false
}

const label = computed(() => {
  const { start, end } = model.value
  if (start && end) return `${formatDate(start)} – ${formatDate(end)}`
  if (start) return `${formatDate(start)} – …`
  return undefined
})
</script>

<template>
  <Popover v-model:open="open">
    <PopoverTrigger as-child>
      <Button variant="outline" :disabled="disabled" class="w-full justify-start font-normal" :class="!label && 'text-muted-foreground'">
        <CalendarRangeIcon class="size-4" />
        <span class="truncate">{{ label ?? placeholder }}</span>
      </Button>
    </PopoverTrigger>
    <PopoverContent class="w-auto p-0" align="start">
      <RangeCalendar :model-value="value" :number-of-months="2" initial-focus @update:model-value="update" />
    </PopoverContent>
  </Popover>
</template>
