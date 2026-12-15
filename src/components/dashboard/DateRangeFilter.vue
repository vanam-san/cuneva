<script setup lang="ts">
import { CalendarDate, getLocalTimeZone, today as todayDate } from '@internationalized/date'
import { CalendarIcon } from '@lucide/vue'
import type { DateRange as RekaDateRange } from 'reka-ui'
import { computed, ref, shallowRef } from 'vue'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { RangeCalendar } from '@/components/ui/range-calendar'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { presetRange, type DateRange } from '@/data/dashboard'
import { formatDate } from '@/lib/format'

import type { RangePreset } from '@/data/dashboard'

const props = defineProps<{ preset: RangePreset; range: DateRange }>()
const emit = defineEmits<{ change: [preset: RangePreset, range: DateRange] }>()

const PRESETS: { id: Exclude<RangePreset, 'custom'>; label: string; days: number }[] = [
  { id: '7d', label: '7D', days: 7 },
  { id: '30d', label: '30D', days: 30 },
  { id: '90d', label: '90D', days: 90 },
  { id: '12m', label: '12M', days: 365 },
]

function choose(id: unknown) {
  const p = PRESETS.find((x) => x.id === id)
  if (p) emit('change', p.id, presetRange(p.days))
}

const open = ref(false)
const toCal = (d: Date) => new CalendarDate(d.getFullYear(), d.getMonth() + 1, d.getDate())
const draft = shallowRef<RekaDateRange>({ start: toCal(props.range.start), end: toCal(props.range.end) })
const maxValue = todayDate(getLocalTimeZone())
const minValue = maxValue.subtract({ days: 729 })

function apply(value: RekaDateRange) {
  draft.value = value
  if (value.start && value.end) {
    const tz = getLocalTimeZone()
    emit('change', 'custom', { start: value.start.toDate(tz), end: value.end.toDate(tz) })
    open.value = false
  }
}

const label = computed(
  () => `${formatDate(props.range.start, { month: 'short', day: 'numeric' })} – ${formatDate(props.range.end, { month: 'short', day: 'numeric', year: 'numeric' })}`,
)
</script>

<template>
  <div class="flex flex-wrap items-center gap-2">
    <ToggleGroup
      type="single"
      variant="outline"
      size="sm"
      :model-value="preset === 'custom' ? undefined : preset"
      aria-label="Date range preset"
      @update:model-value="choose"
    >
      <ToggleGroupItem v-for="p in PRESETS" :key="p.id" :value="p.id" class="px-3">{{ p.label }}</ToggleGroupItem>
    </ToggleGroup>
    <Popover v-model:open="open">
      <PopoverTrigger as-child>
        <Button variant="outline" size="sm" :class="preset === 'custom' ? 'border-primary' : ''">
          <CalendarIcon class="size-4" />
          <span class="tabular-nums">{{ label }}</span>
        </Button>
      </PopoverTrigger>
      <PopoverContent class="w-auto p-0" align="end">
        <RangeCalendar
          :model-value="draft"
          :number-of-months="2"
          :max-value="maxValue"
          :min-value="minValue"
          initial-focus
          @update:model-value="apply"
        />
      </PopoverContent>
    </Popover>
  </div>
</template>
