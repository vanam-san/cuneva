<script setup lang="ts">
import { Card, CardContent } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'

/**
 * A few totals, such as income, expense and net. Rows on a phone, so a long amount shows whole;
 * side by side where there is room.
 */
defineProps<{
  items: { label: string; value: string; hint?: string }[]
  loading?: boolean
}>()
</script>

<template>
  <Card class="py-0">
    <CardContent class="flex flex-col divide-y px-4 sm:flex-row sm:flex-wrap sm:divide-y-0 sm:p-4">
      <div
        v-for="s in items"
        :key="s.label"
        class="flex flex-wrap items-center justify-between gap-x-3 py-3 sm:flex-1 sm:flex-col sm:items-start sm:justify-start sm:px-2 sm:py-1"
      >
        <p class="text-muted-foreground text-sm">{{ s.label }}</p>
        <Skeleton v-if="loading" class="h-6 w-24" />
        <div v-else class="text-right whitespace-nowrap tabular-nums sm:text-left">
          <p class="text-base font-semibold sm:text-xl">{{ s.value }}</p>
          <p v-if="s.hint" class="text-muted-foreground text-xs">{{ s.hint }}</p>
        </div>
      </div>
    </CardContent>
  </Card>
</template>
