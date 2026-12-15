<script setup lang="ts">
import { Donut } from '@unovis/ts'
import { VisDonut, VisSingleContainer } from '@unovis/vue'
import { ChartContainer, ChartTooltip, ChartTooltipContent, componentToString, type ChartConfig } from '@/components/ui/chart'
import { TRAFFIC_SOURCES } from '@/data/dashboard'
import { formatNumber } from '@/lib/format'

const props = defineProps<{ sessions: number }>()

type Slice = { key: string; label: string; share: number; value: number }

const config = Object.fromEntries(
  TRAFFIC_SOURCES.map((s, i) => [s.key, { label: s.label, color: `var(--chart-${i + 1})` }]),
) satisfies ChartConfig

const slices = (): Slice[] => TRAFFIC_SOURCES.map((s) => ({ ...s, value: Math.round((props.sessions * s.share) / 100) }))
</script>

<template>
  <!-- Side by side only when the card itself is wide enough (container query), so the legend
       never spills out of the narrow third-width card on large screens. -->
  <div class="@container">
    <div class="flex flex-col items-center gap-4 @sm:flex-row">
      <ChartContainer :config="config" class="aspect-square h-[180px] w-[180px] shrink-0">
        <VisSingleContainer :data="slices()" :margin="{ top: 8, bottom: 8 }">
          <VisDonut
            :value="(d: Slice) => d.value"
            :color="(d: Slice) => `var(--color-${d.key})`"
            :arc-width="26"
            :pad-angle="0.02"
            :corner-radius="4"
            :central-label="formatNumber(sessions, true)"
            central-sub-label="sessions"
          />
          <ChartTooltip
            :triggers="{ [Donut.selectors.segment]: componentToString(config, ChartTooltipContent, { hideLabel: true })! }"
          />
        </VisSingleContainer>
      </ChartContainer>
      <ul class="w-full min-w-0 space-y-2 text-sm">
        <li v-for="(s, i) in slices()" :key="s.key" class="flex items-center gap-2">
          <span class="size-2.5 shrink-0 rounded-sm" :style="{ background: `var(--chart-${i + 1})` }" aria-hidden="true" />
          <span class="flex-1">{{ s.label }}</span>
          <span class="text-muted-foreground tabular-nums">{{ formatNumber(s.value) }}</span>
          <span class="w-10 text-right font-medium tabular-nums">{{ s.share }}%</span>
        </li>
      </ul>
    </div>
  </div>
</template>
