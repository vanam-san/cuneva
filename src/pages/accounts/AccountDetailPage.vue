<script setup lang="ts">
import { ArchiveIcon, ArchiveRestoreIcon, ArrowLeftIcon, CircleAlertIcon, LockIcon, PencilIcon, Trash2Icon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { RouterLink, useRouter } from 'vue-router'
import { toast } from 'vue-sonner'
import AccountDialog from '@/components/ledger/AccountDialog.vue'
import TransactionRegister from '@/components/ledger/TransactionRegister.vue'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { TYPE_LABEL } from '@/lib/accounts'
import { parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

const props = defineProps<{ id: string }>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const router = useRouter()
const confirm = useConfirm()

onMounted(() => void ledger.load())

const account = computed(() => ledger.accountById.get(props.id) ?? null)
const balance = computed(() => ledger.balanceById.get(props.id) ?? null)
const decimals = computed(() => (account.value ? ledger.decimals(account.value.currency) : 2))
const money = (minor: number) => formatMoney(minor, account.value?.currency ?? ledger.baseCurrency, decimals.value)

const editOpen = ref(false)
const busy = ref(false)

async function setArchived(archived: boolean) {
  if (!account.value) return
  busy.value = true
  try {
    await api.accountSetArchived(account.value.id, archived)
    await ledger.changed()
    toast.success(archived ? 'Account archived' : 'Account restored', {
      description: archived ? 'It is hidden from pickers; its history stays in reports and net worth.' : undefined,
    })
  } catch (e) {
    toast.error('Not changed', { description: errorMessage(e) })
  } finally {
    busy.value = false
  }
}

async function remove() {
  if (!account.value) return
  const ok = await confirm({ title: `Delete “${account.value.name}”?`, description: 'Only an account without transactions can be deleted.', confirmLabel: 'Delete', destructive: true })
  if (!ok) return
  busy.value = true
  try {
    await api.accountDelete(account.value.id)
    await ledger.changed()
    toast.success('Account deleted')
    await router.push('/accounts')
  } catch (e) {
    toast.error('Not deleted', { description: errorMessage(e) })
  } finally {
    busy.value = false
  }
}

// --------------------------------------------------------------------------- reconcile
const reconcileOpen = ref(false)
const statementDate = ref(todayIso())
const statementBalance = ref('')
const reconciling = ref(false)
const reconcileError = ref<string | null>(null)

function openReconcile() {
  statementDate.value = todayIso()
  statementBalance.value = ''
  reconcileError.value = null
  reconcileOpen.value = true
}

async function reconcile() {
  if (!account.value) return
  reconcileError.value = null
  let amount: number
  try {
    amount = parseAmountInput(statementBalance.value, decimals.value)
  } catch (e) {
    return void (reconcileError.value = errorMessage(e))
  }
  reconciling.value = true
  try {
    const result = await api.accountReconcile({ accountId: account.value.id, statementDate: statementDate.value, statementBalance: amount })
    await ledger.changed()
    reconcileOpen.value = false
    toast.success('Reconciled', { description: `${result.reconciled} transaction${result.reconciled === 1 ? '' : 's'} locked to the statement.` })
  } catch (e) {
    reconcileError.value = errorMessage(e)
  } finally {
    reconciling.value = false
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
    <Button as-child variant="ghost" size="sm" class="-ml-2">
      <RouterLink to="/accounts"><ArrowLeftIcon aria-hidden="true" /> Accounts</RouterLink>
    </Button>

    <LoadErrorState v-if="ledger.error && !ledger.loaded" title="The account could not be loaded" :message="ledger.error" @retry="ledger.load(true)" />
    <div v-else-if="!ledger.loaded && ledger.loading" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
      <Spinner class="size-4" /> Loading…
    </div>
    <Alert v-else-if="ledger.loaded && !account" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>Account not found</AlertTitle>
      <AlertDescription>It may have been deleted. <RouterLink to="/accounts" class="underline">Back to accounts</RouterLink></AlertDescription>
    </Alert>

    <template v-else-if="account">
      <div class="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
        <div class="min-w-0">
          <h1 class="flex flex-wrap items-center gap-2 text-2xl font-semibold tracking-tight">
            <span class="min-w-0 wrap-anywhere">{{ account.name }}</span>
            <Badge v-if="account.archived" variant="outline"><ArchiveIcon aria-hidden="true" /> Archived</Badge>
            <Badge v-if="!account.onBudget" variant="secondary">Off-budget</Badge>
          </h1>
          <p class="text-muted-foreground mt-1 text-sm">{{ TYPE_LABEL[account.type] }} · {{ account.currency }}</p>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button variant="outline" :disabled="busy" @click="openReconcile"><LockIcon aria-hidden="true" /> Reconcile</Button>
          <Button variant="outline" :disabled="busy" @click="editOpen = true"><PencilIcon aria-hidden="true" /> Edit</Button>
          <Button v-if="!account.archived" variant="outline" :disabled="busy" @click="setArchived(true)"><ArchiveIcon aria-hidden="true" /> Archive</Button>
          <Button v-else variant="outline" :disabled="busy" @click="setArchived(false)"><ArchiveRestoreIcon aria-hidden="true" /> Restore</Button>
          <Button v-if="!balance?.transactionCount" variant="ghost" class="text-destructive" :disabled="busy" @click="remove">
            <Trash2Icon aria-hidden="true" /> Delete
          </Button>
        </div>
      </div>

      <!-- Side by side while the amounts fit, then one below the other. -->
      <div class="flex flex-col gap-4 sm:flex-row sm:flex-wrap *:sm:flex-1">
        <Card>
          <CardContent class="pt-6">
            <p class="text-muted-foreground text-sm">Balance</p>
            <p class="text-2xl font-semibold whitespace-nowrap tabular-nums">{{ money(balance?.balance ?? account.openingBalance) }}</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent class="pt-6">
            <p class="text-muted-foreground text-sm">Cleared balance</p>
            <p class="text-2xl font-semibold whitespace-nowrap tabular-nums">{{ money(balance?.clearedBalance ?? account.openingBalance) }}</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent class="pt-6">
            <p class="text-muted-foreground text-sm">Opening balance</p>
            <p class="text-2xl font-semibold whitespace-nowrap tabular-nums">{{ money(account.openingBalance) }}</p>
            <p class="text-muted-foreground text-xs">on {{ account.openingDate }}</p>
          </CardContent>
        </Card>
      </div>

      <TransactionRegister :account-id="account.id" />

      <AccountDialog v-model:open="editOpen" :account="account" />

      <Dialog v-model:open="reconcileOpen">
        <DialogContent class="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Reconcile with a statement</DialogTitle>
            <DialogDescription>
              Enter the closing balance printed on your bank statement. When the cleared balance on that date matches, every
              cleared transaction up to it is locked as reconciled.
            </DialogDescription>
          </DialogHeader>
          <form id="reconcile-form" class="space-y-4" novalidate @submit.prevent="reconcile">
            <div class="space-y-2">
              <Label for="rec-date">Statement date</Label>
              <Input id="rec-date" v-model="statementDate" type="date" required />
            </div>
            <div class="space-y-2">
              <Label for="rec-balance">Statement balance ({{ account.currency }})</Label>
              <Input id="rec-balance" v-model="statementBalance" inputmode="decimal" autocomplete="off" class="tabular-nums" required />
            </div>
            <p v-if="reconcileError" class="text-destructive text-sm" role="alert">{{ reconcileError }}</p>
          </form>
          <DialogFooter>
            <Button variant="ghost" :disabled="reconciling" @click="reconcileOpen = false">Cancel</Button>
            <Button type="submit" form="reconcile-form" :disabled="reconciling || !statementBalance.trim()">
              <Spinner v-if="reconciling" class="size-4" />
              Reconcile
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </template>
  </div>
</template>
