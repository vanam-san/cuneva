<script setup lang="ts">
import { computed } from 'vue'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { LOCALES, type LocaleId } from '@/config/settings'
import { formatCurrency, formatDate, formatNumber } from '@/lib/format'
import { useSettingsStore } from '@/stores/settings'

const store = useSettingsStore()
const sample = new Date(2026, 2, 14, 15, 30)
const preview = computed(() => ({
  date: formatDate(sample, { dateStyle: 'full' }),
  time: sample.toLocaleTimeString(store.locale, { hour: 'numeric', minute: '2-digit', hour12: store.settings.timeFormat === '12h' }),
  number: formatNumber(1234567.891),
  currency: formatCurrency(1234.5),
}))
const weekStart = computed({
  get: () => String(store.settings.weekStartsOn),
  set: (v: string) => v && (store.settings.weekStartsOn = v === '0' ? 0 : 1),
})
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="text-base">Region</CardTitle>
        <CardDescription>Controls date, time and number formatting. Interface text stays in English.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <Label for="locale">Format locale</Label>
          <Select :model-value="store.settings.locale" @update:model-value="(v) => (store.settings.locale = v as LocaleId)">
            <SelectTrigger id="locale" class="w-60"><SelectValue /></SelectTrigger>
            <SelectContent><SelectItem v-for="l in LOCALES" :key="l.id" :value="l.id">{{ l.label }}</SelectItem></SelectContent>
          </Select>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-4">
          <Label>Week starts on</Label>
          <ToggleGroup v-model="weekStart" type="single" variant="outline" aria-label="Week starts on">
            <ToggleGroupItem value="1">Monday</ToggleGroupItem>
            <ToggleGroupItem value="0">Sunday</ToggleGroupItem>
          </ToggleGroup>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-4">
          <Label>Time format</Label>
          <ToggleGroup v-model="store.settings.timeFormat" type="single" variant="outline" aria-label="Time format">
            <ToggleGroupItem value="24h">24-hour</ToggleGroupItem>
            <ToggleGroupItem value="12h">12-hour</ToggleGroupItem>
          </ToggleGroup>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader><CardTitle class="text-base">Preview</CardTitle></CardHeader>
      <CardContent>
        <dl class="grid gap-3 text-sm sm:grid-cols-2">
          <div><dt class="text-muted-foreground">Date</dt><dd class="font-medium">{{ preview.date }}</dd></div>
          <div><dt class="text-muted-foreground">Time</dt><dd class="font-medium">{{ preview.time }}</dd></div>
          <div><dt class="text-muted-foreground">Number</dt><dd class="font-medium tabular-nums">{{ preview.number }}</dd></div>
          <div><dt class="text-muted-foreground">Currency</dt><dd class="font-medium tabular-nums">{{ preview.currency }}</dd></div>
        </dl>
      </CardContent>
    </Card>
  </div>
</template>
