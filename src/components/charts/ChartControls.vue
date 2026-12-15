<script setup lang="ts">
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import { Toggle } from '@/components/ui/toggle'
import type { ChartControl, ControlValues } from '@/data/charts'

const props = defineProps<{ controls: ChartControl[]; series: string[] }>()
const values = defineModel<ControlValues>({ required: true })

function set(id: string, value: ControlValues[string]) {
  values.value = { ...values.value, [id]: value }
}

function toggleSeries(id: string, name: string, on: boolean) {
  const current = (values.value[id] as string[] | undefined) ?? props.series
  const next = on ? [...new Set([...current, name])] : current.filter((s) => s !== name)
  // Keep at least one series visible so the chart never goes blank.
  if (next.length) set(id, next)
}
</script>

<template>
  <div class="space-y-5">
    <template v-for="control in controls" :key="control.id">
      <div v-if="control.type === 'switch'" class="flex items-center justify-between gap-3">
        <Label :for="`ctl-${control.id}`" class="font-normal">{{ control.label }}</Label>
        <Switch :id="`ctl-${control.id}`" :model-value="values[control.id] === true" @update:model-value="set(control.id, $event)" />
      </div>

      <div v-else-if="control.type === 'select'" class="space-y-1.5">
        <Label class="font-normal">{{ control.label }}</Label>
        <Select :model-value="String(values[control.id])" @update:model-value="set(control.id, String($event))">
          <SelectTrigger class="w-full" :aria-label="control.label"><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="o in control.options" :key="o.value" :value="o.value">{{ o.label }}</SelectItem>
          </SelectContent>
        </Select>
      </div>

      <div v-else-if="control.type === 'slider'" class="space-y-2">
        <div class="flex items-center justify-between">
          <Label class="font-normal">{{ control.label }}</Label>
          <span class="text-muted-foreground font-mono text-xs tabular-nums">{{ values[control.id] }}{{ control.unit ?? '' }}</span>
        </div>
        <Slider
          :model-value="[Number(values[control.id])]"
          :min="control.min"
          :max="control.max"
          :step="control.step"
          :aria-label="control.label"
          @update:model-value="(v) => v?.[0] !== undefined && set(control.id, v[0])"
        />
      </div>

      <div v-else-if="control.type === 'series' && series.length > 1" class="space-y-2">
        <Label class="font-normal">{{ control.label }}</Label>
        <div class="flex flex-wrap gap-1.5">
          <Toggle
            v-for="name in series"
            :key="name"
            size="sm"
            variant="outline"
            class="h-7 px-2.5 text-xs"
            :model-value="((values[control.id] as string[] | undefined) ?? series).includes(name)"
            @update:model-value="toggleSeries(control.id, name, $event)"
          >
            {{ name }}
          </Toggle>
        </div>
      </div>
    </template>
  </div>
</template>
