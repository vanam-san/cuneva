<script setup lang="ts">
import { DownloadIcon, ImageIcon } from '@lucide/vue'
import type { EChartsOption } from 'echarts'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import EChart from '@/components/charts/EChart.vue'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import type { ChartTheme } from '@/composables/useChartTheme'
import { downloadText } from '@/lib/export'
import { errorMessage } from '@/services/db'

/**
 * One chart with its title, PNG and CSV export, and loading and empty states. The chart is
 * drawn only once the card scrolls near the screen, so a long page opens quickly on a phone.
 */
const props = withDefaults(
  defineProps<{
    title: string
    description?: string
    option: EChartsOption
    theme: ChartTheme
    /** Read aloud in place of the chart. */
    label: string
    /** File name without extension, for both exports. */
    fileStem: string
    csv: () => string
    loading?: boolean
    empty?: boolean
    emptyText?: string
    height?: string
  }>(),
  { description: undefined, loading: false, empty: false, emptyText: 'Nothing to show for this period.', height: '320px' },
)

const root = ref<HTMLElement>()
const chart = ref<InstanceType<typeof EChart>>()
const seen = ref(typeof IntersectionObserver === 'undefined')
let observer: IntersectionObserver | undefined

onMounted(() => {
  if (seen.value || !root.value) return
  observer = new IntersectionObserver(
    (entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        seen.value = true
        observer?.disconnect()
      }
    },
    { rootMargin: '200px' },
  )
  observer.observe(root.value)
})
onBeforeUnmount(() => observer?.disconnect())

function exportPng() {
  chart.value?.exportPng(props.fileStem)
}

async function exportCsv() {
  try {
    const saved = await downloadText(`${props.fileStem}.csv`, props.csv(), 'text/csv;charset=utf-8')
    if (saved) toast.success('CSV saved', { description: saved })
  } catch (e) {
    toast.error('Could not save the CSV', { description: errorMessage(e) })
  }
}
</script>

<template>
  <div ref="root">
    <Card class="gap-3">
      <CardHeader class="flex flex-row flex-wrap items-start justify-between gap-2">
        <div class="min-w-0">
          <CardTitle class="text-base">{{ title }}</CardTitle>
          <CardDescription v-if="description">{{ description }}</CardDescription>
        </div>
        <div class="flex gap-2">
          <Button variant="outline" size="sm" :disabled="loading || empty || !seen" :aria-label="`Save ${title} as PNG`" @click="exportPng">
            <ImageIcon aria-hidden="true" /> PNG
          </Button>
          <Button variant="outline" size="sm" :disabled="loading || empty" :aria-label="`Save ${title} as CSV`" @click="exportCsv">
            <DownloadIcon aria-hidden="true" /> CSV
          </Button>
        </div>
      </CardHeader>
      <CardContent>
        <Skeleton v-if="loading || !seen" class="w-full" :style="{ height }" />
        <p v-else-if="empty" class="text-muted-foreground py-12 text-center text-sm">{{ emptyText }}</p>
        <EChart v-else ref="chart" :option="option" :theme="theme" :height="height" :label="label" />
        <slot />
      </CardContent>
    </Card>
  </div>
</template>
