<script setup lang="ts">
import { RouterLink } from 'vue-router'
import PanelCard from '@/components/dashboard/PanelCard.vue'
import { Skeleton } from '@/components/ui/skeleton'
import { useDashboardData, useDashboardQuery } from '@/composables/useDashboardData'
import type { Transaction } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

defineProps<{ title: string }>()

const ledger = useLedgerStore()
const source = useDashboardData()
const { data: recent, loading, error, load } = useDashboardQuery(source.transactions)

const amountOf = (t: Transaction) => formatMoney(t.amount, ledger.accountCurrency(t.accountId), ledger.decimals(ledger.accountCurrency(t.accountId)))
const titleOf = (t: Transaction) =>
  (t.payeeId && ledger.payeeById.get(t.payeeId)?.name) ||
  (t.transferAccountId ? `Transfer ${t.amount < 0 ? 'to' : 'from'} ${ledger.accountById.get(t.transferAccountId)?.name ?? 'account'}` : t.notes || 'Transaction')
const subtitleOf = (t: Transaction) =>
  [t.date, ledger.accountById.get(t.accountId)?.name, t.splits.length ? 'Split' : t.categoryId ? ledger.categoryById.get(t.categoryId)?.name : null].filter(Boolean).join(' · ')
</script>

<template>
  <PanelCard :title="title" to="/transactions" link="All transactions" :error="error" @retry="load">
    <div v-if="loading" class="space-y-2"><Skeleton v-for="i in 3" :key="i" class="h-10 w-full" /></div>
    <p v-else-if="!recent?.length" class="text-muted-foreground text-sm">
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
  </PanelCard>
</template>
