<script setup lang="ts">
import { ArrowRightIcon, ChartAreaIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { CHART_DEMOS } from '@/data/charts'
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader
      title="Charts"
      description="Apache ECharts demonstrations with datasets, palettes, tooltips, legends, filters and PNG/SVG export."
      :icon="ChartAreaIcon"
    >
      <template #actions><DemoBadge label="Synthetic datasets" /></template>
    </PageHeader>
    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
      <RouterLink
        v-for="(demo, i) in CHART_DEMOS"
        :key="demo.slug"
        :to="`/charts/${demo.slug}`"
        class="group bg-card hover:border-primary/40 focus-visible:ring-ring/50 flex flex-col gap-2 rounded-xl border p-4 transition-colors outline-none focus-visible:ring-[3px]"
      >
        <div class="flex items-center justify-between">
          <span class="text-muted-foreground font-mono text-xs">{{ String(i + 1).padStart(2, '0') }}</span>
          <ArrowRightIcon class="text-muted-foreground size-4 transition-transform group-hover:translate-x-0.5" />
        </div>
        <p class="font-medium">{{ demo.title }}</p>
        <p class="text-muted-foreground text-sm">{{ demo.description }}</p>
        <p class="text-muted-foreground mt-auto pt-2 text-xs">{{ demo.datasets.length }} datasets · {{ demo.controls.length }} controls</p>
      </RouterLink>
    </div>
  </div>
</template>
