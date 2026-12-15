<script setup lang="ts">
import { VisArea, VisAxis, VisGroupedBar, VisLine, VisXYContainer } from '@unovis/vue'
import { computed } from 'vue'
import { ChartContainer, ChartCrosshair, ChartTooltip, ChartTooltipContent, componentToString, type ChartConfig } from '@/components/ui/chart'
import { formatDate, formatNumber } from '@/lib/format'

type Row = Record<string, number | Date> & { label: Date }

const props = withDefaults(
  defineProps<{
    data: Row[]
    config: ChartConfig
    keys: string[]
    kind: 'area' | 'line' | 'bar'
    /** Bucket size in days, for axis labels. */
    bucketDays: number
  }>(),
  {},
)

const x = (_: Row, i: number) => i
const ys = computed(() => props.keys.map((k) => (d: Row) => Number(d[k])))
const colors = computed(() => props.keys.map((k) => `var(--color-${k})`))

const fmtLabel = (d: Date) =>
  props.bucketDays >= 30
    ? formatDate(d, { month: 'short', year: '2-digit' })
    : formatDate(d, { month: 'short', day: 'numeric' })
const tickFormat = (i: number) => {
  const row = props.data[Math.round(i)]
  return row ? fmtLabel(row.label) : ''
}
const tooltip = componentToString(props.config, ChartTooltipContent, {
  labelFormatter: (i: number | Date) => {
    const row = props.data[Math.round(Number(i))]
    return row ? (props.bucketDays === 1 ? formatDate(row.label) : `${props.bucketDays === 7 ? 'Week of' : 'Month of'} ${fmtLabel(row.label)}`) : ''
  },
})
</script>

<template>
  <ChartContainer :config="config" class="aspect-auto h-[240px] w-full" cursor>
    <VisXYContainer :data="data" :margin="{ left: 4, right: 8 }" :y-domain="[0, undefined]">
      <template v-if="kind === 'area'">
        <VisArea :x="x" :y="ys" :color="(_: Row, i: number) => colors[i]" :opacity="0.25" />
        <VisLine :x="x" :y="ys" :color="(_: Row, i: number) => colors[i]" :line-width="2" />
      </template>
      <VisLine v-else-if="kind === 'line'" :x="x" :y="ys" :color="(_: Row, i: number) => colors[i]" :line-width="2" />
      <VisGroupedBar v-else :x="x" :y="ys" :color="(_: Row, i: number) => colors[i]" :rounded-corners="4" :bar-padding="0.2" />
      <VisAxis type="x" :x="x" :tick-line="false" :domain-line="false" :grid-line="false" :num-ticks="6" :tick-format="tickFormat" />
      <VisAxis type="y" :num-ticks="4" :tick-line="false" :domain-line="false" :tick-format="(v: number) => formatNumber(v, true)" />
      <ChartTooltip />
      <ChartCrosshair :template="tooltip" :color="(_: Row, i: number) => colors[i % colors.length]" />
    </VisXYContainer>
  </ChartContainer>
</template>
