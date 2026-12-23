<script setup lang="ts">
import { TriangleAlertIcon } from '@lucide/vue'
import { computed } from 'vue'
import { RouterLink } from 'vue-router'

/** Says when amounts were left out because they have no exchange rate (D23). */
const props = defineProps<{ sources: ({ missingRates: number; missingCurrencies: string[] } | null)[] }>()
const currencies = computed(() => [...new Set(props.sources.flatMap((s) => (s?.missingRates ? s.missingCurrencies : [])))])
/** The same amounts can be missing from each source, so the largest count is the honest one. */
const count = computed(() => Math.max(0, ...props.sources.map((s) => s?.missingRates ?? 0)))
</script>

<template>
  <p v-if="count" class="text-muted-foreground flex flex-wrap items-center gap-x-2 gap-y-1 text-sm">
    <TriangleAlertIcon class="size-4 shrink-0" aria-hidden="true" />
    <span>{{ count }} {{ currencies.join(', ') }} amount{{ count === 1 ? ' has' : 's have' }} no exchange rate and {{ count === 1 ? 'is' : 'are' }} left out.</span>
    <RouterLink to="/settings/currency" class="underline underline-offset-4">Add a rate</RouterLink>
  </p>
</template>
