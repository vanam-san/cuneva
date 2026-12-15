<script setup lang="ts">
import { ArrowLeftIcon, ArrowRightIcon, DownloadIcon, LoaderIcon } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { toast } from 'vue-sonner'
import ChartControls from '@/components/charts/ChartControls.vue'
import EChart from '@/components/charts/EChart.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useChartTheme } from '@/composables/useChartTheme'
import { CHART_DEMOS, findChartDemo, type ControlValues } from '@/data/charts'
import { PALETTES, type PaletteId } from '@/lib/echarts'
import { ensureWorldMap } from '@/lib/worldMap'

const props = defineProps<{ slug: string }>()

const demo = computed(() => findChartDemo(props.slug)!)
const index = computed(() => CHART_DEMOS.findIndex((d) => d.slug === props.slug))
const prev = computed(() => CHART_DEMOS[index.value - 1])
const next = computed(() => CHART_DEMOS[index.value + 1])

const dataset = ref('')
const palette = ref<PaletteId>('theme')
const values = ref<ControlValues>({})
const mapReady = ref(false)
const chart = ref<InstanceType<typeof EChart>>()
const theme = useChartTheme(() => palette.value)

function defaults() {
  const d = demo.value
  dataset.value = d.datasets[0]?.id ?? ''
  values.value = Object.fromEntries(
    d.controls.filter((c) => c.type !== 'series').map((c) => [c.id, (c as { default: boolean | string | number }).default]),
  )
}

watch(() => props.slug, defaults, { immediate: true })
// Series selections do not carry over between datasets with different series.
watch(dataset, () => {
  const seriesIds = demo.value.controls.filter((c) => c.type === 'series').map((c) => c.id)
  if (seriesIds.length) values.value = Object.fromEntries(Object.entries(values.value).filter(([k]) => !seriesIds.includes(k)))
})

watch(
  () => demo.value.needsWorldMap,
  async (needs) => {
    if (!needs) return
    try {
      await ensureWorldMap()
      mapReady.value = true
    } catch (e) {
      toast.error('Could not load the bundled world map', { description: String(e) })
    }
  },
  { immediate: true },
)

const series = computed(() => demo.value.seriesFor?.(dataset.value) ?? [])
const option = computed(() => {
  void mapReady.value
  return demo.value.build({ dataset: dataset.value, values: values.value, theme: theme.value })
})
const fileName = computed(() => `${demo.value.slug}-${dataset.value}`)

function exportAs(kind: 'png' | 'svg') {
  if (kind === 'png') chart.value?.exportPng(fileName.value)
  else chart.value?.exportSvg(fileName.value)
  toast.success(`Exported ${fileName.value}.${kind}`)
}
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader :title="`${demo.title} chart`" :description="demo.description">
      <template #actions>
        <DemoBadge />
        <DropdownMenu>
          <DropdownMenuTrigger as-child>
            <Button variant="outline" size="sm"><DownloadIcon class="size-4" /> Export</Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem @select="exportAs('png')">PNG image (2×)</DropdownMenuItem>
            <DropdownMenuItem @select="exportAs('svg')">SVG vector</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </template>
    </PageHeader>

    <div class="grid gap-6 lg:grid-cols-[1fr_17rem]">
      <Card class="min-w-0 lg:order-1">
        <CardHeader class="flex flex-row flex-wrap items-center justify-between gap-3 pb-2">
          <CardTitle class="text-base">{{ demo.datasets.find((d) => d.id === dataset)?.label }}</CardTitle>
        </CardHeader>
        <CardContent>
          <div v-if="demo.needsWorldMap && !mapReady" class="text-muted-foreground grid h-[420px] place-items-center text-sm">
            <span class="flex items-center gap-2"><LoaderIcon class="size-4 animate-spin" /> Loading map data…</span>
          </div>
          <EChart v-else ref="chart" :option="option" :theme="theme" height="clamp(280px, 55vh, 480px)" :label="`${demo.title} chart of ${dataset}`" />
        </CardContent>
      </Card>

      <Card class="lg:order-2">
        <CardHeader class="pb-2"><CardTitle class="text-base">Controls</CardTitle></CardHeader>
        <CardContent class="space-y-5">
          <div class="space-y-1.5">
            <Label class="font-normal">Dataset</Label>
            <Select v-model="dataset">
              <SelectTrigger class="w-full" aria-label="Dataset"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="d in demo.datasets" :key="d.id" :value="d.id">{{ d.label }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="space-y-1.5">
            <Label class="font-normal">Colors</Label>
            <Select v-model="palette">
              <SelectTrigger class="w-full" aria-label="Color palette"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem v-for="(p, id) in PALETTES" :key="id" :value="id">{{ p.label }}</SelectItem>
              </SelectContent>
            </Select>
            <div class="flex gap-1 pt-1" aria-hidden="true">
              <span v-for="c in theme.palette.slice(0, 7)" :key="c" class="h-2 flex-1 rounded-full" :style="{ background: c }" />
            </div>
          </div>
          <ChartControls v-model="values" :controls="demo.controls" :series="series" />
          <Button variant="ghost" size="sm" class="w-full" @click="defaults">Reset controls</Button>
        </CardContent>
      </Card>
    </div>

    <nav class="flex justify-between gap-3" aria-label="Chart pages">
      <Button v-if="prev" variant="outline" as-child>
        <RouterLink :to="`/charts/${prev.slug}`"><ArrowLeftIcon class="size-4" /> {{ prev.title }}</RouterLink>
      </Button>
      <span v-else />
      <Button v-if="next" variant="outline" as-child>
        <RouterLink :to="`/charts/${next.slug}`">{{ next.title }} <ArrowRightIcon class="size-4" /></RouterLink>
      </Button>
    </nav>
  </div>
</template>
