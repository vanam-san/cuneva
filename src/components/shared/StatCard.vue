<script setup lang="ts">
import { TrendingDownIcon, TrendingUpIcon } from '@lucide/vue'
import type { Component } from 'vue'
import { Card, CardContent } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import { formatPercent } from '@/lib/format'

withDefaults(
  defineProps<{
    title: string
    value: string
    /** Relative change, e.g. 0.12 for +12%. */
    delta?: number
    icon?: Component
    hint?: string
    loading?: boolean
    /** When true, a decrease is good (e.g. error rate). */
    invert?: boolean
  }>(),
  { loading: false, invert: false },
)
</script>

<template>
  <Card class="gap-0 py-0">
    <CardContent class="space-y-2 p-4 sm:p-5">
      <div class="text-muted-foreground flex items-center justify-between text-sm">
        <span>{{ title }}</span>
        <component :is="icon" v-if="icon" class="size-4" aria-hidden="true" />
      </div>
      <Skeleton v-if="loading" class="h-8 w-28" />
      <p v-else class="text-lg font-semibold tracking-tight whitespace-nowrap tabular-nums sm:text-2xl">{{ value }}</p>
      <div v-if="delta !== undefined || hint" class="flex items-center gap-1.5 text-xs">
        <span
          v-if="delta !== undefined && !loading"
          class="inline-flex items-center gap-0.5 rounded px-1 py-0.5 font-medium tabular-nums"
          :class="(delta >= 0) !== invert ? 'bg-success/15 text-success' : 'bg-destructive/15 text-destructive'"
        >
          <TrendingUpIcon v-if="delta >= 0" class="size-3" aria-hidden="true" />
          <TrendingDownIcon v-else class="size-3" aria-hidden="true" />
          {{ formatPercent(delta) }}
        </span>
        <span v-if="hint" class="text-muted-foreground">{{ hint }}</span>
      </div>
    </CardContent>
  </Card>
</template>
