<script setup lang="ts">
import { computed } from 'vue'
import ChartCard from '@/components/charts/ChartCard.vue'
import { chartView, type ChartContext } from '@/components/charts/chartViews'
import { chartInfo, type ChartId } from '@/config/charts'

/** One chart of the catalogue, drawn from the data in `context`. */
const props = defineProps<{
  chart: ChartId
  context: ChartContext
  loading?: boolean
  /** Shown in place of the catalogue's title. */
  title?: string
  /** Which period and account this is, shown before the description. */
  scope?: string
}>()

const view = computed(() => chartView(props.chart, props.context))
</script>

<template>
  <ChartCard
    :title="title || chartInfo(chart).title"
    :description="scope ? `${scope}. ${view.description}` : view.description"
    :option="view.option"
    :theme="context.theme"
    :label="view.label"
    :file-stem="view.fileStem"
    :csv="view.csv"
    :loading="loading"
    :empty="view.empty"
    :empty-text="view.emptyText"
    :height="view.height"
  >
    <template v-if="$slots.actions" #actions><slot name="actions" /></template>
    <slot />
  </ChartCard>
</template>
