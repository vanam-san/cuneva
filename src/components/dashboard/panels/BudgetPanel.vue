<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import MissingRates from '@/components/dashboard/MissingRates.vue'
import PanelCard from '@/components/dashboard/PanelCard.vue'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import { useDashboardData, useDashboardQuery } from '@/composables/useDashboardData'
import { spentShare } from '@/lib/budget'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

defineProps<{ title: string }>()

const ledger = useLedgerStore()
const source = useDashboardData()
const { data: budget, loading, error, load } = useDashboardQuery(source.budget)

const money = (minor: number) => formatMoney(minor, budget.value?.currency ?? ledger.baseCurrency, budget.value?.decimals ?? 2)
const funds = computed(() => (budget.value ? budget.value.lines.reduce((s, l) => s + Math.max(0, l.carried + l.assigned), 0) : 0))
const spent = computed(() => -(budget.value?.activity ?? 0))
const spentPct = computed(() => (funds.value > 0 ? Math.min(100, Math.round((spent.value / funds.value) * 100)) : null))
/** The overall monthly budget (D27), when one is set: shown in place of the category total. */
const monthly = computed(() => budget.value?.monthly ?? null)
const monthlyPct = computed(() => (monthly.value && monthly.value.available > 0 ? Math.max(0, Math.min(100, Math.round((monthly.value.spent / monthly.value.available) * 100))) : null))

/** Categories over budget first, then the closest to it (80% or more). */
const watchList = computed(() =>
  (budget.value?.lines ?? [])
    .map((l) => ({ line: l, share: spentShare(l), name: ledger.categoryById.get(l.categoryId)?.name ?? 'Category' }))
    .filter((x) => (x.line.budgeted && x.line.available < 0) || (x.share !== null && x.share >= 0.8))
    .sort((a, b) => a.line.available - b.line.available)
    .slice(0, 5),
)
</script>

<template>
  <PanelCard
    :title="title"
    :description="monthly ? 'Spent against your monthly budget and budget categories.' : 'Spent from budget categories against what they hold.'"
    to="/budget"
    link="Budget"
    :error="error"
    @retry="load"
  >
    <Skeleton v-if="loading" class="h-16 w-full" />
    <template v-else-if="budget">
      <div v-if="monthly">
        <div class="flex justify-between text-sm tabular-nums">
          <span>{{ money(monthly.spent) }} spent</span>
          <span class="text-muted-foreground">of {{ money(monthly.available) }} this month</span>
        </div>
        <Progress
          v-if="monthlyPct !== null"
          :model-value="monthlyPct"
          class="mt-2"
          :class="monthly.left < 0 ? '[&>*]:bg-destructive' : ''"
          :aria-label="`${monthlyPct}% of the monthly budget spent`"
        />
        <p class="mt-2 text-sm tabular-nums" :class="monthly.left < 0 ? 'text-destructive font-medium' : 'text-muted-foreground'">
          {{ monthly.left < 0 ? `${money(-monthly.left)} over the monthly budget` : `${money(monthly.left)} left` }}<template v-if="monthly.carried > 0">, {{ money(monthly.carried) }} carried in from last month</template>
        </p>
      </div>
      <div v-if="!monthly || spentPct !== null">
        <div class="flex justify-between text-sm tabular-nums">
          <span>{{ money(spent) }} spent</span>
          <span class="text-muted-foreground">of {{ money(funds) }}</span>
        </div>
        <Progress v-if="spentPct !== null" :model-value="spentPct" class="mt-2" :aria-label="`${spentPct}% of the budget spent`" />
        <p v-else class="text-muted-foreground mt-2 text-sm">Nothing assigned yet. <RouterLink to="/budget" class="underline underline-offset-4">Assign money</RouterLink></p>
      </div>
      <div v-if="watchList.length">
        <p class="mb-2 text-sm font-medium">{{ budget.overspent ? `${budget.overspent} overspent` : 'Nearly spent' }}</p>
        <ul class="space-y-2">
          <li v-for="w in watchList" :key="w.line.categoryId" class="flex items-center justify-between gap-2 text-sm">
            <span class="truncate">{{ w.name }}</span>
            <span class="tabular-nums" :class="w.line.available < 0 ? 'text-destructive font-medium' : 'text-muted-foreground'">
              {{ w.line.available < 0 ? `${money(-w.line.available)} over` : `${money(w.line.available)} left` }}
            </span>
          </li>
        </ul>
      </div>
      <p v-else-if="spentPct !== null" class="text-muted-foreground text-sm">Every category is under 80% of its money.</p>
      <MissingRates :sources="[budget]" />
    </template>
  </PanelCard>
</template>
