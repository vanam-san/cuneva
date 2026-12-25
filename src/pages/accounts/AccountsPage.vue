<script setup lang="ts">
import { ArchiveIcon, ChevronRightIcon, CircleAlertIcon, InfoIcon, PlusIcon, WalletIcon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { RouterLink } from 'vue-router'
import AccountDialog from '@/components/ledger/AccountDialog.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { Label } from '@/components/ui/label'
import { TYPE_LABEL } from '@/lib/accounts'
import { ledgerBackend, PREVIEW_NOTICE, type Account } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

const ledger = useLedgerStore()
const preview = ledgerBackend().kind === 'preview'
const showArchived = ref(false)
const dialogOpen = ref(false)

onMounted(() => void ledger.load(true))

const money = (minor: number, code: string) => formatMoney(minor, code, ledger.decimals(code))

const sections = computed(() => {
  const visible = ledger.accounts.filter((a) => showArchived.value || !a.archived)
  const sort = (list: Account[]) => [...list].sort((a, b) => a.sortOrder - b.sortOrder || a.name.localeCompare(b.name))
  return [
    { title: 'Budget accounts', hint: 'Spending from these counts in the budget.', accounts: sort(visible.filter((a) => a.onBudget && !ledger.isLiability(a))) },
    { title: 'Cards and loans', hint: 'What you owe.', accounts: sort(visible.filter((a) => ledger.isLiability(a))) },
    { title: 'Off-budget', hint: 'Emergency fund, investments and other assets: net worth only.', accounts: sort(visible.filter((a) => !a.onBudget && !ledger.isLiability(a))) },
  ].filter((s) => s.accounts.length)
})

const archivedCount = computed(() => ledger.accounts.filter((a) => a.archived).length)
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Accounts" description="Balances and net worth, per currency." :icon="WalletIcon">
      <template #actions>
        <Button @click="dialogOpen = true"><PlusIcon aria-hidden="true" /> Add account</Button>
      </template>
    </PageHeader>

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <div v-if="ledger.loading && !ledger.loaded" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
      <Spinner class="size-4" /> Loading accounts…
    </div>
    <Alert v-else-if="ledger.error" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>Accounts could not be loaded</AlertTitle>
      <AlertDescription>
        {{ ledger.error }}
        <Button variant="outline" size="sm" class="mt-2" @click="ledger.load(true)">Try again</Button>
      </AlertDescription>
    </Alert>

    <template v-else-if="ledger.loaded">
      <!-- Net worth -->
      <section v-if="ledger.totals.length" aria-labelledby="net-worth" class="grid grid-cols-[repeat(auto-fill,minmax(min(100%,16rem),1fr))] gap-4">
        <h2 id="net-worth" class="sr-only">Net worth</h2>
        <Card v-for="t in ledger.totals" :key="t.currency">
          <CardHeader class="pb-2">
            <CardTitle class="text-muted-foreground text-sm font-medium">Net worth · {{ t.currency }}</CardTitle>
          </CardHeader>
          <CardContent class="space-y-1">
            <p class="text-2xl font-semibold tabular-nums">{{ money(t.net, t.currency) }}</p>
            <p class="text-muted-foreground text-xs tabular-nums">
              Assets {{ money(t.assets, t.currency) }} · Owed {{ money(t.liabilities, t.currency) }}
            </p>
          </CardContent>
        </Card>
      </section>

      <div v-if="!ledger.accounts.length" class="flex flex-col items-center gap-3 rounded-lg border border-dashed px-4 py-12 text-center">
        <WalletIcon class="text-muted-foreground size-8" aria-hidden="true" />
        <p class="font-medium">No accounts yet</p>
        <p class="text-muted-foreground max-w-sm text-sm">Add your cash, bank accounts and cards to start recording transactions.</p>
        <Button @click="dialogOpen = true"><PlusIcon aria-hidden="true" /> Add account</Button>
      </div>

      <section v-for="s in sections" :key="s.title" class="@container space-y-2" :aria-label="s.title">
        <div>
          <h2 class="text-base font-semibold">{{ s.title }}</h2>
          <p class="text-muted-foreground text-xs">{{ s.hint }}</p>
        </div>
        <ul class="grid grid-cols-1 gap-2 @2xl:grid-cols-2">
          <li v-for="a in s.accounts" :key="a.id">
            <RouterLink
              :to="`/accounts/${a.id}`"
              class="bg-card hover:bg-muted/50 focus-visible:ring-ring flex items-center gap-3 rounded-lg border p-3 transition-colors outline-none focus-visible:ring-2"
            >
              <div class="min-w-0 flex-1">
                <p class="flex items-center gap-2 font-medium">
                  <span class="truncate">{{ a.name }}</span>
                  <Badge v-if="a.archived" variant="outline"><ArchiveIcon aria-hidden="true" /> Archived</Badge>
                </p>
                <p class="text-muted-foreground text-xs">
                  {{ TYPE_LABEL[a.type] }} · {{ ledger.balanceById.get(a.id)?.transactionCount ?? 0 }} transactions
                </p>
              </div>
              <div class="text-right">
                <p class="font-semibold tabular-nums" :class="(ledger.balanceById.get(a.id)?.balance ?? 0) < 0 ? 'text-destructive' : ''">
                  {{ money(ledger.balanceById.get(a.id)?.balance ?? a.openingBalance, a.currency) }}
                </p>
                <p class="text-muted-foreground text-xs tabular-nums">
                  Cleared {{ money(ledger.balanceById.get(a.id)?.clearedBalance ?? a.openingBalance, a.currency) }}
                </p>
              </div>
              <ChevronRightIcon class="text-muted-foreground size-4 shrink-0" aria-hidden="true" />
            </RouterLink>
          </li>
        </ul>
      </section>

      <div v-if="archivedCount" class="flex items-center gap-3">
        <Switch id="show-archived" v-model="showArchived" />
        <Label for="show-archived">Show {{ archivedCount }} archived account{{ archivedCount === 1 ? '' : 's' }}</Label>
      </div>
    </template>

    <AccountDialog v-model:open="dialogOpen" />
  </div>
</template>
