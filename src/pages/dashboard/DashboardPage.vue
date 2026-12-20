<script setup lang="ts">
import { ArrowRightIcon, CircleAlertIcon, LandmarkIcon, LayoutDashboardIcon, PiggyBankIcon, TrendingDownIcon, TrendingUpIcon, TriangleAlertIcon } from '@lucide/vue'
import { computed, defineAsyncComponent, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import UpcomingList from '@/components/planning/UpcomingList.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import StatCard from '@/components/shared/StatCard.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import { spentShare } from '@/lib/budget'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type BudgetView, type Report, type Transaction } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

/**
 * This month at a glance: spending against budget, overspent categories, net worth in the base
 * currency, what is coming up and the latest transactions.
 */
// Charts load after the first screen, so ECharts never slows the dashboard down.
const DashboardCharts = defineAsyncComponent(() => import('@/components/dashboard/DashboardCharts.vue'))

const api = ledgerBackend()
const ledger = useLedgerStore()

const budget = ref<BudgetView | null>(null)
const report = ref<Report | null>(null)
const recent = ref<Transaction[]>([])
const loading = ref(true)
const error = ref<string | null>(null)

async function load() {
  error.value = null
  try {
    await ledger.load()
    const today = todayIso()
    const [b, r, t] = await Promise.all([
      api.budgetView(today.slice(0, 7)),
      api.reportRun({ from: `${today.slice(0, 7)}-01`, to: today }),
      api.transactionList({ limit: 6 }),
    ])
    budget.value = b
    report.value = r
    recent.value = t
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

onMounted(load)
watch(() => ledger.revision, () => void load())

const cur = computed(() => budget.value?.currency ?? ledger.baseCurrency)
const dec = computed(() => budget.value?.decimals ?? 2)
const money = (minor: number) => formatMoney(minor, cur.value, dec.value)
const worth = computed(() => report.value?.netWorth.at(-1) ?? null)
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

const amountOf = (t: Transaction) => formatMoney(t.amount, ledger.accountCurrency(t.accountId), ledger.decimals(ledger.accountCurrency(t.accountId)))
const titleOf = (t: Transaction) =>
  (t.payeeId && ledger.payeeById.get(t.payeeId)?.name) ||
  (t.transferAccountId ? `Transfer ${t.amount < 0 ? 'to' : 'from'} ${ledger.accountById.get(t.transferAccountId)?.name ?? 'account'}` : t.notes || 'Transaction')
const subtitleOf = (t: Transaction) =>
  [t.date, ledger.accountById.get(t.accountId)?.name, t.splits.length ? 'Split' : t.categoryId ? ledger.categoryById.get(t.categoryId)?.name : null].filter(Boolean).join(' · ')
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Dashboard" description="This month at a glance: spending against budget, balances and what is coming up." :icon="LayoutDashboardIcon" />

    <Alert v-if="error" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>The dashboard could not be loaded</AlertTitle>
      <AlertDescription class="flex flex-wrap items-center gap-2">{{ error }} <Button size="sm" variant="outline" @click="load">Try again</Button></AlertDescription>
    </Alert>

    <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
      <StatCard title="To budget" :value="money(budget?.toBudget ?? 0)" :icon="PiggyBankIcon" :loading="loading" :hint="budget && budget.toBudget < 0 ? 'More assigned than came in' : 'Money without a job yet'" />
      <StatCard title="Net worth" :value="money(worth?.net ?? 0)" :icon="LandmarkIcon" :loading="loading" :hint="`Debts ${money(worth?.liabilities ?? 0)}`" />
      <StatCard title="Income this month" :value="money(report?.income ?? 0)" :icon="TrendingUpIcon" :loading="loading" />
      <StatCard title="Spent this month" :value="money(-(report?.expense ?? 0))" :icon="TrendingDownIcon" :loading="loading" />
    </div>

    <Alert v-if="(budget?.missingRates ?? 0) + (report?.missingRates ?? 0) > 0">
      <TriangleAlertIcon aria-hidden="true" />
      <AlertDescription class="flex flex-wrap items-center gap-2">
        Some {{ [...new Set([...(budget?.missingCurrencies ?? []), ...(report?.missingCurrencies ?? [])])].join(', ') }} amounts have no exchange rate and are left out.
        <RouterLink to="/settings/currency" class="underline underline-offset-4">Add a rate</RouterLink>
      </AlertDescription>
    </Alert>

    <DashboardCharts v-if="!loading && report" :spending="report.spending" :budget-line="monthly?.available ?? null" />

    <div class="grid gap-6 lg:grid-cols-2">
      <Card>
        <CardHeader class="flex flex-row items-start justify-between gap-2">
          <div class="space-y-1.5">
            <CardTitle class="text-base">Budget this month</CardTitle>
            <CardDescription>{{ monthly ? 'Spent against your monthly budget and budget categories.' : 'Spent from budget categories against what they hold.' }}</CardDescription>
          </div>
          <RouterLink to="/budget" class="text-muted-foreground flex items-center gap-1 text-sm underline-offset-4 hover:underline">
            Budget <ArrowRightIcon class="size-4" aria-hidden="true" />
          </RouterLink>
        </CardHeader>
        <CardContent class="space-y-4">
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
          </template>
        </CardContent>
      </Card>

      <Card>
        <CardHeader class="flex flex-row items-start justify-between gap-2">
          <div class="space-y-1.5">
            <CardTitle class="text-base">Upcoming</CardTitle>
            <CardDescription>Scheduled items due in the next 14 days.</CardDescription>
          </div>
          <RouterLink to="/schedules" class="text-muted-foreground flex items-center gap-1 text-sm underline-offset-4 hover:underline">
            Schedules <ArrowRightIcon class="size-4" aria-hidden="true" />
          </RouterLink>
        </CardHeader>
        <CardContent><UpcomingList :days="14" :limit="6" /></CardContent>
      </Card>
    </div>

    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-2">
        <div class="space-y-1.5">
          <CardTitle class="text-base">Recent transactions</CardTitle>
        </div>
        <RouterLink to="/transactions" class="text-muted-foreground flex items-center gap-1 text-sm underline-offset-4 hover:underline">
          All transactions <ArrowRightIcon class="size-4" aria-hidden="true" />
        </RouterLink>
      </CardHeader>
      <CardContent>
        <div v-if="loading" class="space-y-2"><Skeleton v-for="i in 3" :key="i" class="h-10 w-full" /></div>
        <p v-else-if="!recent.length" class="text-muted-foreground text-sm">
          No transactions yet. <RouterLink to="/transactions" class="underline underline-offset-4">Add the first one</RouterLink>
        </p>
        <ul v-else class="divide-y">
          <li v-for="t in recent" :key="t.id" class="flex items-center justify-between gap-3 py-2">
            <div class="min-w-0">
              <p class="truncate text-sm font-medium">{{ titleOf(t) }}</p>
              <p class="text-muted-foreground truncate text-xs">{{ subtitleOf(t) }}</p>
            </div>
            <span class="shrink-0 text-sm tabular-nums" :class="t.amount > 0 ? 'text-success' : ''">{{ amountOf(t) }}</span>
          </li>
        </ul>
      </CardContent>
    </Card>
  </div>
</template>
