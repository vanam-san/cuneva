<script setup lang="ts">
import {
  ActivityIcon,
  DollarSignIcon,
  DownloadIcon,
  FilePlusIcon,
  PercentIcon,
  RefreshCwIcon,
  ShoppingCartIcon,
  UserPlusIcon,
  UsersIcon,
} from '@lucide/vue'
import { computed, ref } from 'vue'
import { RouterLink } from 'vue-router'
import { toast } from 'vue-sonner'
import DateRangeFilter from '@/components/dashboard/DateRangeFilter.vue'
import TrafficDonut from '@/components/dashboard/TrafficDonut.vue'
import TrendChart from '@/components/dashboard/TrendChart.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import StatCard from '@/components/shared/StatCard.vue'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import type { ChartConfig } from '@/components/ui/chart'
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import {
  bucketize,
  dailyMetrics,
  delta,
  inRange,
  presetRange,
  previousRange,
  recentActivities,
  recentTransactions,
  sum,
  type DateRange,
  type RangePreset,
  type TransactionStatus,
} from '@/data/dashboard'
import { downloadText, toCsv } from '@/lib/export'
import { formatCurrency, formatDate, formatNumber, formatPercent } from '@/lib/format'
import { formatRelativeTime } from '@/utils/time'

const all = dailyMetrics()
const preset = ref<RangePreset>('30d')
const range = ref<DateRange>(presetRange(30))
const loading = ref(false)

const current = computed(() => inRange(all, range.value))
const previous = computed(() => inRange(all, previousRange(range.value)))
const buckets = computed(() => bucketize(current.value))
const bucketDays = computed(() => (current.value.length <= 62 ? 1 : current.value.length <= 190 ? 7 : 30))

const totals = computed(() => {
  const c = current.value
  const p = previous.value
  const conv = (rows: typeof c) => (sum(rows, 'sessions') ? sum(rows, 'orders') / sum(rows, 'sessions') : 0)
  return {
    revenue: { value: sum(c, 'revenue'), delta: delta(sum(c, 'revenue'), sum(p, 'revenue')) },
    orders: { value: sum(c, 'orders'), delta: delta(sum(c, 'orders'), sum(p, 'orders')) },
    users: { value: sum(c, 'users'), delta: delta(sum(c, 'users'), sum(p, 'users')) },
    conversion: { value: conv(c), delta: delta(conv(c), conv(p)) },
    sessions: sum(c, 'sessions'),
  }
})

type TrendTab = 'revenue' | 'users' | 'orders'
const trend = ref<TrendTab>('revenue')
const trendConfig: Record<TrendTab, { keys: string[]; kind: 'area' | 'line' | 'bar'; config: ChartConfig }> = {
  revenue: { keys: ['revenue'], kind: 'area', config: { revenue: { label: 'Revenue ($)', color: 'var(--chart-1)' } } },
  users: {
    keys: ['users', 'returning'],
    kind: 'line',
    config: { users: { label: 'Active users', color: 'var(--chart-1)' }, returning: { label: 'Returning', color: 'var(--chart-2)' } },
  },
  orders: { keys: ['orders'], kind: 'bar', config: { orders: { label: 'Orders', color: 'var(--chart-3)' } } },
}

const performance = computed(() => {
  // Derived from the selected range so the cards respond to the filter.
  const load = Math.min(1, totals.value.sessions / (current.value.length * 4200 || 1))
  return [
    { label: 'Uptime', value: 99.97, display: '99.97%', target: 'SLA 99.9%', tone: 'success' },
    { label: 'p95 latency', value: 38 + load * 40, display: `${Math.round(180 + load * 140)} ms`, target: 'Budget 400 ms', tone: 'default' },
    { label: 'Error rate', value: 12 + load * 20, display: `${(0.12 + load * 0.3).toFixed(2)}%`, target: 'Budget 1%', tone: 'default' },
    { label: 'Monthly goal', value: Math.min(100, (totals.value.revenue.value / (current.value.length * 2200 || 1)) * 100), display: '', target: 'Revenue target', tone: 'default' },
  ]
})

const transactions = recentTransactions()
const activities = recentActivities()
const statusVariant: Record<TransactionStatus, string> = {
  paid: 'bg-success/15 text-success border-transparent',
  pending: 'bg-warning/15 text-foreground border-transparent',
  refunded: 'bg-muted text-muted-foreground border-transparent',
  failed: 'bg-destructive/15 text-destructive border-transparent',
}

function onRange(p: RangePreset, r: DateRange) {
  preset.value = p
  range.value = r
}

function refresh() {
  loading.value = true
  setTimeout(() => {
    loading.value = false
    toast.success('Dashboard refreshed', { description: 'Demo data is regenerated deterministically.' })
  }, 700)
}

async function exportReport() {
  const csv = toCsv(current.value, [
    { header: 'date', value: (r) => r.date.toISOString().slice(0, 10) },
    { header: 'revenue', value: (r) => r.revenue },
    { header: 'orders', value: (r) => r.orders },
    { header: 'users', value: (r) => r.users },
    { header: 'sessions', value: (r) => r.sessions },
  ])
  if (!(await downloadText(`dashboard-${range.value.start.toISOString().slice(0, 10)}_${range.value.end.toISOString().slice(0, 10)}.csv`, csv, 'text/csv'))) return
  toast.success(`Exported ${current.value.length} days`)
}

function createInvoice() {
  toast.success('Draft invoice INV-1042 created', {
    description: 'Simulated action — nothing is sent.',
    action: { label: 'Undo', onClick: () => toast.info('Draft discarded') },
  })
}

const inviteOpen = ref(false)
const inviteEmail = ref('')
const inviteError = ref('')
function sendInvite() {
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(inviteEmail.value)) {
    inviteError.value = 'Enter a valid email address.'
    return
  }
  toast.success(`Invitation queued for ${inviteEmail.value}`, { description: 'Demo only — no email is sent.' })
  inviteOpen.value = false
  inviteEmail.value = ''
  inviteError.value = ''
}

const quickActions = [
  { label: 'New invoice', icon: FilePlusIcon, run: createInvoice },
  { label: 'Invite member', icon: UserPlusIcon, run: () => (inviteOpen.value = true) },
  { label: 'Export CSV', icon: DownloadIcon, run: exportReport },
  { label: 'Refresh', icon: RefreshCwIcon, run: refresh },
]
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-6 p-4 sm:p-6 lg:p-8">
    <div class="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
      <div>
        <div class="flex items-center gap-2">
          <h1 class="text-2xl font-semibold tracking-tight">Dashboard</h1>
          <DemoBadge />
        </div>
        <p class="text-muted-foreground mt-1 text-sm">
          {{ formatDate(range.start) }} – {{ formatDate(range.end) }} · compared with the previous {{ current.length }} days
        </p>
      </div>
      <DateRangeFilter :preset="preset" :range="range" @change="onRange" />
    </div>

    <section aria-label="Key metrics" class="grid grid-cols-2 gap-3 lg:grid-cols-4 lg:gap-4">
      <StatCard title="Revenue" :value="formatCurrency(totals.revenue.value, 'USD', true)" :delta="totals.revenue.delta" :icon="DollarSignIcon" hint="vs prior" :loading="loading" />
      <StatCard title="Orders" :value="formatNumber(totals.orders.value)" :delta="totals.orders.delta" :icon="ShoppingCartIcon" hint="vs prior" :loading="loading" />
      <StatCard title="Active users" :value="formatNumber(totals.users.value, true)" :delta="totals.users.delta" :icon="UsersIcon" hint="vs prior" :loading="loading" />
      <StatCard title="Conversion" :value="formatPercent(totals.conversion.value, 2).replace('+', '')" :delta="totals.conversion.delta" :icon="PercentIcon" hint="orders / sessions" :loading="loading" />
    </section>

    <div class="grid gap-4 lg:grid-cols-3">
      <Card class="min-w-0 lg:col-span-2">
        <CardHeader>
          <CardTitle>Performance over time</CardTitle>
          <CardDescription>
            {{ bucketDays === 1 ? 'Daily' : bucketDays === 7 ? 'Weekly' : 'Monthly' }} totals for the selected range
          </CardDescription>
          <CardAction>
            <Tabs v-model="trend">
              <TabsList>
                <TabsTrigger value="revenue">Revenue</TabsTrigger>
                <TabsTrigger value="users">Users</TabsTrigger>
                <TabsTrigger value="orders">Orders</TabsTrigger>
              </TabsList>
            </Tabs>
          </CardAction>
        </CardHeader>
        <CardContent>
          <TrendChart
            :key="`${trend}-${buckets.length}`"
            :data="buckets"
            :keys="trendConfig[trend].keys"
            :kind="trendConfig[trend].kind"
            :config="trendConfig[trend].config"
            :bucket-days="bucketDays"
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Traffic sources</CardTitle>
          <CardDescription>Share of sessions in range</CardDescription>
        </CardHeader>
        <CardContent>
          <TrafficDonut :key="totals.sessions" :sessions="totals.sessions" />
        </CardContent>
      </Card>
    </div>

    <section aria-label="Service performance" class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4 lg:gap-4">
      <Card v-for="p in performance" :key="p.label" class="gap-3 py-4">
        <CardContent class="space-y-3 px-4">
          <div class="flex items-baseline justify-between">
            <span class="text-muted-foreground text-sm">{{ p.label }}</span>
            <span class="font-semibold tabular-nums">{{ p.display || `${Math.round(p.value)}%` }}</span>
          </div>
          <Progress :model-value="p.value" :aria-label="`${p.label} ${Math.round(p.value)}%`" />
          <p class="text-muted-foreground text-xs">{{ p.target }}</p>
        </CardContent>
      </Card>
    </section>

    <div class="grid gap-4 lg:grid-cols-3">
      <Card class="min-w-0 lg:col-span-2">
        <CardHeader>
          <CardTitle>Recent transactions</CardTitle>
          <CardDescription>Latest {{ transactions.length }} payments</CardDescription>
          <CardAction><Button variant="outline" size="sm" as-child><RouterLink to="/tables">View all</RouterLink></Button></CardAction>
        </CardHeader>
        <CardContent>
          <!-- Table on wide screens, cards on narrow screens (no horizontal overflow). -->
          <Table class="hidden sm:table">
            <TableHeader>
              <TableRow>
                <TableHead>Customer</TableHead>
                <TableHead>Plan</TableHead>
                <TableHead>Status</TableHead>
                <TableHead class="text-right">Amount</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow v-for="t in transactions" :key="t.id">
                <TableCell>
                  <p class="font-medium">{{ t.customer }}</p>
                  <p class="text-muted-foreground text-xs">{{ t.id }} · {{ formatRelativeTime(t.date) }}</p>
                </TableCell>
                <TableCell>{{ t.plan }}</TableCell>
                <TableCell><Badge variant="outline" :class="statusVariant[t.status]" class="capitalize">{{ t.status }}</Badge></TableCell>
                <TableCell class="text-right tabular-nums">{{ formatCurrency(t.amount) }}</TableCell>
              </TableRow>
            </TableBody>
          </Table>
          <ul class="divide-y sm:hidden">
            <li v-for="t in transactions" :key="t.id" class="flex items-center justify-between gap-3 py-3">
              <div class="min-w-0">
                <p class="truncate font-medium">{{ t.customer }}</p>
                <p class="text-muted-foreground text-xs">{{ t.plan }} · {{ formatRelativeTime(t.date) }}</p>
              </div>
              <div class="text-right">
                <p class="tabular-nums">{{ formatCurrency(t.amount) }}</p>
                <Badge variant="outline" :class="statusVariant[t.status]" class="capitalize">{{ t.status }}</Badge>
              </div>
            </li>
          </ul>
        </CardContent>
      </Card>

      <div class="flex flex-col gap-4">
        <Card>
          <CardHeader><CardTitle>Quick actions</CardTitle></CardHeader>
          <CardContent class="grid grid-cols-2 gap-2">
            <Button v-for="a in quickActions" :key="a.label" variant="outline" class="h-auto flex-col gap-1.5 py-3" :disabled="loading && a.label === 'Refresh'" @click="a.run">
              <component :is="a.icon" class="size-4" :class="{ 'animate-spin': loading && a.label === 'Refresh' }" />
              <span class="text-xs">{{ a.label }}</span>
            </Button>
          </CardContent>
        </Card>
        <Card class="flex-1">
          <CardHeader>
            <CardTitle class="flex items-center gap-2"><ActivityIcon class="size-4" /> Recent activity</CardTitle>
          </CardHeader>
          <CardContent>
            <ol class="space-y-4">
              <li v-for="a in activities" :key="a.id" class="flex gap-3">
                <Avatar class="size-8"><AvatarFallback class="text-[11px]">{{ a.initials }}</AvatarFallback></Avatar>
                <div class="min-w-0 text-sm">
                  <p><span class="font-medium">{{ a.actor }}</span> <span class="text-muted-foreground">{{ a.action }}</span> {{ a.target }}</p>
                  <p class="text-muted-foreground text-xs">{{ formatRelativeTime(a.date) }}</p>
                </div>
              </li>
            </ol>
          </CardContent>
        </Card>
      </div>
    </div>

    <Dialog v-model:open="inviteOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Invite a team member</DialogTitle>
          <DialogDescription>Demo only — the invitation is simulated and no email is sent.</DialogDescription>
        </DialogHeader>
        <form class="space-y-2" novalidate @submit.prevent="sendInvite">
          <Label for="invite-email">Email address</Label>
          <Input id="invite-email" v-model="inviteEmail" type="email" placeholder="name@example.com" :aria-invalid="!!inviteError" aria-describedby="invite-error" />
          <p v-if="inviteError" id="invite-error" class="text-destructive text-sm">{{ inviteError }}</p>
          <DialogFooter class="pt-2">
            <DialogClose as-child><Button type="button" variant="outline">Cancel</Button></DialogClose>
            <Button type="submit">Send invite</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  </div>
</template>
