<script setup lang="ts">
import { LandmarkIcon, PiggyBankIcon, TrendingDownIcon, TrendingUpIcon } from '@lucide/vue'
import { computed } from 'vue'
import MissingRates from '@/components/dashboard/MissingRates.vue'
import StatCard from '@/components/shared/StatCard.vue'
import { Button } from '@/components/ui/button'
import { useDashboardData, useDashboardQuery } from '@/composables/useDashboardData'
import { periodRange } from '@/lib/period'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

defineProps<{ title: string }>()

const ledger = useLedgerStore()
const source = useDashboardData()
const { data, loading, error, load } = useDashboardQuery(async () => {
  const { from, to } = periodRange('month')
  const [budget, report] = await Promise.all([source.budget(), source.report(from, to)])
  return { budget, report }
})

const budget = computed(() => data.value?.budget ?? null)
const report = computed(() => data.value?.report ?? null)
const worth = computed(() => report.value?.netWorth.at(-1) ?? null)
const money = (minor: number) => formatMoney(minor, budget.value?.currency ?? ledger.baseCurrency, budget.value?.decimals ?? 2)
</script>

<template>
  <section :aria-label="title" class="space-y-3">
    <div v-if="error" class="flex flex-wrap items-center gap-2 text-sm" role="alert">
      <span class="text-destructive">{{ error }}</span>
      <Button size="sm" variant="outline" @click="load">Try again</Button>
    </div>
    <!-- Two or four in a row while the amounts fit; a card with a longer amount takes a row of its own. -->
    <div v-else class="flex flex-wrap gap-3 *:flex-1 *:basis-[calc(50%-0.375rem)] *:lg:basis-[calc(25%-0.5625rem)]">
      <StatCard title="To budget" :value="money(budget?.toBudget ?? 0)" :icon="PiggyBankIcon" :loading="loading" :hint="budget && budget.toBudget < 0 ? 'More assigned than came in' : undefined" />
      <StatCard title="Net worth" :value="money(worth?.net ?? 0)" :icon="LandmarkIcon" :loading="loading" :hint="`Debts ${money(worth?.liabilities ?? 0)}`" />
      <StatCard title="Income this month" :value="money(report?.income ?? 0)" :icon="TrendingUpIcon" :loading="loading" />
      <StatCard title="Spent this month" :value="money(-(report?.expense ?? 0))" :icon="TrendingDownIcon" :loading="loading" />
    </div>
    <MissingRates :sources="[budget, report]" />
  </section>
</template>
