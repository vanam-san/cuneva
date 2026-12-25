<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { TYPE_LABEL } from '@/lib/accounts'
import { minorToPad, parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ACCOUNT_TYPES, OFF_BUDGET_TYPES, ledgerBackend, type Account, type AccountType } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

/** Create or edit an account. */
const props = defineProps<{ open: boolean; account?: Account | null }>()
const emit = defineEmits<{ 'update:open': [open: boolean]; saved: [account: Account] }>()

const ledger = useLedgerStore()
const name = ref('')
const type = ref<AccountType>('checking')
const currency = ref('')
const onBudget = ref(true)
const opening = ref('')
const openingDate = ref(todayIso())
const notes = ref('')
const saving = ref(false)
const error = ref<string | null>(null)

const hasTransactions = computed(() => !!props.account && (ledger.balanceById.get(props.account.id)?.transactionCount ?? 0) > 0)

watch(
  () => props.open,
  (open) => {
    if (!open) return
    error.value = null
    const a = props.account
    name.value = a?.name ?? ''
    type.value = a?.type ?? 'checking'
    currency.value = a?.currency ?? ledger.baseCurrency
    onBudget.value = a?.onBudget ?? true
    opening.value = a ? minorToPad(a.openingBalance, ledger.decimals(a.currency)) : ''
    if (a && a.openingBalance < 0) opening.value = `-${opening.value}`
    openingDate.value = a?.openingDate ?? todayIso()
    notes.value = a?.notes ?? ''
  },
  { immediate: true },
)

const alwaysOffBudget = computed(() => OFF_BUDGET_TYPES.includes(type.value))

// Cards and loans usually sit outside the budget; their payments are transfers. An emergency
// fund is always outside it.
watch(type, (t, old) => {
  if (alwaysOffBudget.value) onBudget.value = false
  else if (!props.account && old && (t === 'credit_card' || t === 'loan' || t === 'investment')) onBudget.value = t === 'credit_card'
  else if (!props.account && old && OFF_BUDGET_TYPES.includes(old)) onBudget.value = true
})

async function save() {
  error.value = null
  let openingBalance: number
  try {
    openingBalance = opening.value.trim() ? parseAmountInput(opening.value, ledger.decimals(currency.value)) : 0
  } catch (e) {
    return void (error.value = errorMessage(e))
  }
  saving.value = true
  try {
    const input = {
      name: name.value,
      type: type.value,
      currency: currency.value,
      onBudget: onBudget.value,
      openingBalance,
      openingDate: openingDate.value,
      notes: notes.value,
      sortOrder: props.account?.sortOrder ?? 0,
    }
    const api = ledgerBackend()
    const saved = props.account ? await api.accountUpdate(props.account.id, input) : await api.accountCreate(input)
    await ledger.changed()
    emit('saved', saved)
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !saving && emit('update:open', o)">
    <DialogContent class="max-h-[92dvh] overflow-y-auto sm:max-w-md">
      <DialogHeader>
        <DialogTitle>{{ account ? 'Edit account' : 'Add account' }}</DialogTitle>
        <DialogDescription>Balances start from the opening balance on the opening date.</DialogDescription>
      </DialogHeader>
      <form id="account-form" class="space-y-4" novalidate @submit.prevent="save">
        <div class="space-y-2">
          <Label for="acc-name">Name</Label>
          <Input id="acc-name" v-model="name" maxlength="100" required autocomplete="off" />
        </div>
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div class="space-y-2">
            <Label for="acc-type">Type</Label>
            <NativeSelect id="acc-type" v-model="type" class="w-full">
              <NativeSelectOption v-for="t in ACCOUNT_TYPES" :key="t" :value="t">{{ TYPE_LABEL[t] }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="space-y-2">
            <Label for="acc-currency">Currency</Label>
            <NativeSelect id="acc-currency" v-model="currency" class="w-full" :disabled="hasTransactions" aria-describedby="acc-currency-hint">
              <NativeSelectOption v-for="c in ledger.enabledCurrencies" :key="c.code" :value="c.code">{{ c.code }} · {{ c.name }}</NativeSelectOption>
            </NativeSelect>
            <p id="acc-currency-hint" class="text-muted-foreground text-xs">
              {{ hasTransactions ? 'Fixed once the account has transactions.' : 'Switch on more currencies in Settings › Currency.' }}
            </p>
          </div>
          <div class="space-y-2">
            <Label for="acc-opening">Opening balance</Label>
            <Input id="acc-opening" v-model="opening" inputmode="decimal" autocomplete="off" placeholder="0" class="tabular-nums" />
          </div>
          <div class="space-y-2">
            <Label for="acc-opening-date">Opening date</Label>
            <Input id="acc-opening-date" v-model="openingDate" type="date" required />
          </div>
        </div>
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="acc-budget">In the budget</Label>
            <p id="acc-budget-hint" class="text-muted-foreground text-xs">
              {{ alwaysOffBudget ? 'An emergency fund is never counted in To budget, only in net worth.' : 'Off-budget accounts (loans, investments) count only in net worth.' }}
            </p>
          </div>
          <Switch id="acc-budget" v-model="onBudget" :disabled="alwaysOffBudget" aria-describedby="acc-budget-hint" />
        </div>
        <div class="space-y-2">
          <Label for="acc-notes">Notes</Label>
          <Textarea id="acc-notes" v-model="notes" rows="2" maxlength="2000" />
        </div>
        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </form>
      <DialogFooter>
        <Button variant="ghost" :disabled="saving" @click="emit('update:open', false)">Cancel</Button>
        <Button type="submit" form="account-form" :disabled="saving">
          <Spinner v-if="saving" class="size-4" />
          Save
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
