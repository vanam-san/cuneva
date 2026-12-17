<script setup lang="ts">
import { PlusIcon, SplitIcon, Trash2Icon, XIcon } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import AmountPad from '@/components/ledger/AmountPad.vue'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Textarea } from '@/components/ui/textarea'
import { useConfirm } from '@/composables/useConfirm'
import { minorToPad, padToMinor, parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type ClearedState, type Transaction } from '@/services/ledger'
import { CLEARED_LABEL } from '@/services/statements'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

type Kind = 'expense' | 'income' | 'transfer'

interface Part {
  amount: string
  categoryId: string
  notes: string
}

const props = defineProps<{
  open: boolean
  /** The transaction to edit; null to add one. */
  transaction?: Transaction | null
  /** Account preselected for a new transaction. */
  defaultAccountId?: string | null
  /** Quick-add: the amount pad instead of a text field. */
  quick?: boolean
}>()
const emit = defineEmits<{ 'update:open': [open: boolean]; saved: [] }>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const confirm = useConfirm()

const kind = ref<Kind>('expense')
const pad = ref('')
const amountText = ref('')
const accountId = ref('')
const toAccountId = ref('')
const toAmountText = ref('')
const date = ref(todayIso())
const payeeName = ref('')
const categoryId = ref('')
const categoryTouched = ref(false)
const notes = ref('')
const cleared = ref<ClearedState>('uncleared')
const tagIds = ref<string[]>([])
const splitOn = ref(false)
const parts = ref<Part[]>([])
const saving = ref(false)
const error = ref<string | null>(null)

const editing = computed(() => props.transaction ?? null)
const lockedForeign = computed(() => !!editing.value?.foreign && !editing.value.transferId)
const reconciled = computed(() => editing.value?.cleared === 'reconciled')

const fromAccount = computed(() => ledger.accountById.get(accountId.value))
const toAccount = computed(() => ledger.accountById.get(toAccountId.value))
const currency = computed(() => fromAccount.value?.currency ?? ledger.baseCurrency)
const decimals = computed(() => ledger.decimals(currency.value))
const crossCurrency = computed(() => kind.value === 'transfer' && !!toAccount.value && toAccount.value.currency !== currency.value)
/** A transfer has a category only when exactly one side is in the budget. */
const transferCategory = computed(
  () => kind.value === 'transfer' && !!fromAccount.value && !!toAccount.value && fromAccount.value.onBudget !== toAccount.value.onBudget,
)
const accountChoices = computed(() => ledger.accounts.filter((a) => !a.archived || a.id === accountId.value || a.id === toAccountId.value))

function amountOf(text: string, d = decimals.value): number | null {
  if (!text.trim()) return 0
  try {
    return Math.abs(parseAmountInput(text, d))
  } catch {
    return null
  }
}

/** The amount entered, always positive; null when it cannot be read. */
const magnitude = computed<number | null>(() => {
  if (props.quick && !editing.value) {
    try {
      return padToMinor(pad.value, decimals.value)
    } catch {
      return null
    }
  }
  return amountOf(amountText.value)
})

const partsTotal = computed(() => parts.value.reduce<number | null>((sum, p) => {
  const a = amountOf(p.amount)
  return sum === null || a === null ? null : sum + a
}, 0))
const remaining = computed(() => (magnitude.value === null || partsTotal.value === null ? null : magnitude.value - partsTotal.value))

function reset() {
  error.value = null
  categoryTouched.value = false
  const tx = editing.value
  const firstAccount = props.defaultAccountId ?? ledger.openAccounts[0]?.id ?? ''
  if (!tx) {
    kind.value = 'expense'
    pad.value = ''
    amountText.value = ''
    accountId.value = firstAccount
    toAccountId.value = ledger.openAccounts.find((a) => a.id !== firstAccount)?.id ?? ''
    toAmountText.value = ''
    date.value = todayIso()
    payeeName.value = ''
    categoryId.value = ''
    notes.value = ''
    cleared.value = 'uncleared'
    tagIds.value = []
    splitOn.value = false
    parts.value = []
    return
  }
  const d = ledger.decimals(ledger.accountCurrency(tx.accountId))
  date.value = tx.date
  payeeName.value = tx.payeeId ? (ledger.payeeById.get(tx.payeeId)?.name ?? '') : ''
  categoryId.value = tx.categoryId ?? ''
  categoryTouched.value = true
  notes.value = tx.notes
  cleared.value = tx.cleared
  tagIds.value = [...tx.tagIds]
  splitOn.value = tx.splits.length > 0
  parts.value = tx.splits.map((p) => ({ amount: minorToPad(p.amount, d), categoryId: p.categoryId ?? '', notes: p.notes }))
  if (tx.transferId && tx.transferAccountId) {
    kind.value = 'transfer'
    const outgoing = tx.amount < 0
    accountId.value = outgoing ? tx.accountId : tx.transferAccountId
    toAccountId.value = outgoing ? tx.transferAccountId : tx.accountId
    void loadTransferSides(tx, outgoing)
  } else {
    kind.value = tx.amount > 0 ? 'income' : 'expense'
    accountId.value = tx.accountId
    amountText.value = minorToPad(tx.amount, d)
  }
}

/** Fill both amounts of a transfer being edited from its two rows. */
async function loadTransferSides(tx: Transaction, outgoing: boolean) {
  const own = minorToPad(tx.amount, ledger.decimals(ledger.accountCurrency(tx.accountId)))
  if (outgoing) amountText.value = own
  else toAmountText.value = own
  try {
    const others = await api.transactionList({ accountId: tx.transferAccountId!, fromDate: tx.date, toDate: tx.date, limit: 5000 })
    const other = others.find((o) => o.transferId === tx.transferId)
    if (!other) return
    const text = minorToPad(other.amount, ledger.decimals(ledger.accountCurrency(other.accountId)))
    if (outgoing) toAmountText.value = text
    else amountText.value = text
  } catch (e) {
    error.value = errorMessage(e)
  }
}

watch(
  () => props.open,
  (open) => {
    if (open) {
      void ledger.load().then(reset)
    }
  },
  { immediate: true },
)

// Choosing a known payee fills in its usual category, unless a category was chosen by hand.
let payeeLookup = 0
watch(payeeName, async (name) => {
  if (categoryTouched.value || kind.value === 'transfer' || splitOn.value) return
  const payee = ledger.payees.find((p) => p.name.toLowerCase() === name.trim().toLowerCase())
  if (!payee) return
  const ticket = ++payeeLookup
  try {
    const usual = await api.payeeUsualCategory(payee.id)
    if (ticket === payeeLookup && usual && !categoryTouched.value) categoryId.value = usual
  } catch {
    // Only a convenience: the user can still pick a category.
  }
})

function chooseCategory(id: string) {
  categoryId.value = id
  categoryTouched.value = true
}

function toggleSplit() {
  splitOn.value = !splitOn.value
  if (splitOn.value && parts.value.length < 2) {
    const first = magnitude.value ? minorToPad(magnitude.value, decimals.value) : ''
    parts.value = [
      { amount: first, categoryId: categoryId.value, notes: '' },
      { amount: '', categoryId: '', notes: '' },
    ]
  }
}

function toggleTag(id: string) {
  tagIds.value = tagIds.value.includes(id) ? tagIds.value.filter((t) => t !== id) : [...tagIds.value, id]
}

async function resolvePayee(): Promise<string | null> {
  const name = payeeName.value.trim()
  if (!name) return null
  const known = ledger.payees.find((p) => p.name.toLowerCase() === name.toLowerCase())
  if (known) return known.id
  return (await api.payeeCreate({ name })).id
}

async function save() {
  error.value = null
  const amount = magnitude.value
  if (amount === null) return void (error.value = `Enter the amount with at most ${decimals.value} decimal places.`)
  if (amount === 0) return void (error.value = 'Enter an amount.')
  if (!accountId.value) return void (error.value = 'Choose an account.')
  saving.value = true
  try {
    const payeeId = await resolvePayee()
    const tx = editing.value
    if (kind.value === 'transfer') {
      if (!toAccountId.value || toAccountId.value === accountId.value) throw new Error('Choose two different accounts.')
      let toAmount: number | null = null
      if (crossCurrency.value) {
        toAmount = amountOf(toAmountText.value, ledger.decimals(toAccount.value!.currency))
        if (!toAmount) throw new Error(`Enter the amount received in ${toAccount.value!.currency}.`)
      }
      const input = {
        fromAccountId: accountId.value,
        toAccountId: toAccountId.value,
        date: date.value,
        amount,
        toAmount,
        payeeId,
        categoryId: transferCategory.value && categoryId.value ? categoryId.value : null,
        notes: notes.value,
        cleared: cleared.value,
        tagIds: tagIds.value,
      }
      if (tx?.transferId) await api.transferUpdate(tx.transferId, input)
      else await api.transferCreate(input)
    } else {
      const sign = kind.value === 'expense' ? -1 : 1
      let splits: { amount: number; categoryId: string | null; notes: string }[] = []
      if (splitOn.value) {
        if (remaining.value !== 0) throw new Error('The parts must add up to the amount.')
        splits = parts.value.map((p) => ({ amount: sign * (amountOf(p.amount) ?? 0), categoryId: p.categoryId || null, notes: p.notes }))
      }
      const input = {
        accountId: accountId.value,
        date: date.value,
        amount: sign * amount,
        payeeId,
        categoryId: splitOn.value ? null : categoryId.value || null,
        notes: notes.value,
        cleared: cleared.value,
        tagIds: tagIds.value,
        splits,
        foreign: tx && !tx.transferId ? tx.foreign : null,
        scheduleId: tx?.scheduleId ?? null,
      }
      if (tx) await api.transactionUpdate(tx.id, input)
      else await api.transactionCreate(input)
    }
    await ledger.changed()
    emit('saved')
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

async function remove() {
  const tx = editing.value
  if (!tx) return
  const ok = await confirm({
    title: tx.transferId ? 'Delete this transfer?' : 'Delete this transaction?',
    description: tx.transferId ? 'Both sides of the transfer are deleted.' : tx.splits.length ? 'All parts of the split are deleted.' : undefined,
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (!ok) return
  saving.value = true
  try {
    await api.transactionDelete(tx.id)
    await ledger.changed()
    emit('saved')
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

const title = computed(() => (editing.value ? 'Edit transaction' : 'Add transaction'))
const KINDS: { value: Kind; label: string }[] = [
  { value: 'expense', label: 'Expense' },
  { value: 'income', label: 'Income' },
  { value: 'transfer', label: 'Transfer' },
]
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !saving && emit('update:open', o)">
    <DialogContent class="max-h-[92dvh] overflow-y-auto sm:max-w-lg">
      <DialogHeader>
        <DialogTitle>{{ title }}</DialogTitle>
        <DialogDescription v-if="reconciled">This transaction is reconciled with a bank statement. Change it only to correct a mistake.</DialogDescription>
        <DialogDescription v-else class="sr-only">Amount, account, date, payee and category.</DialogDescription>
      </DialogHeader>

      <form id="transaction-form" class="space-y-4" novalidate @submit.prevent="save">
        <div class="bg-muted grid grid-cols-3 gap-1 rounded-lg p-1" role="group" aria-label="Kind">
          <button
            v-for="k in KINDS"
            :key="k.value"
            type="button"
            class="h-9 rounded-md text-sm font-medium transition-colors"
            :class="kind === k.value ? 'bg-background shadow-sm' : 'text-muted-foreground hover:text-foreground'"
            :aria-pressed="kind === k.value"
            :disabled="!!editing && (editing.transferId ? k.value !== 'transfer' : k.value === 'transfer')"
            @click="kind = k.value"
          >
            {{ k.label }}
          </button>
        </div>

        <AmountPad
          v-if="quick && !editing"
          v-model="pad"
          :decimals="decimals"
          :currency="currency"
          :sign="kind === 'income' ? 'in' : 'out'"
        />
        <div v-else class="space-y-2">
          <Label for="tx-amount">Amount ({{ currency }})</Label>
          <Input
            id="tx-amount"
            v-model="amountText"
            inputmode="decimal"
            autocomplete="off"
            class="text-lg tabular-nums"
            :disabled="lockedForeign"
            :aria-describedby="lockedForeign ? 'tx-amount-hint' : undefined"
          />
          <p v-if="lockedForeign" id="tx-amount-hint" class="text-muted-foreground text-xs">
            Entered in {{ editing?.foreign?.currency }}; foreign amounts are edited with currencies (Phase 7).
          </p>
        </div>

        <div class="grid gap-4 sm:grid-cols-2">
          <div class="space-y-2">
            <Label for="tx-account">{{ kind === 'transfer' ? 'From account' : 'Account' }}</Label>
            <NativeSelect id="tx-account" v-model="accountId" class="w-full">
              <NativeSelectOption v-for="a in accountChoices" :key="a.id" :value="a.id">{{ a.name }} ({{ a.currency }})</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="kind === 'transfer'" class="space-y-2">
            <Label for="tx-to-account">To account</Label>
            <NativeSelect id="tx-to-account" v-model="toAccountId" class="w-full">
              <NativeSelectOption value="" disabled>Choose…</NativeSelectOption>
              <NativeSelectOption v-for="a in accountChoices.filter((x) => x.id !== accountId)" :key="a.id" :value="a.id">
                {{ a.name }} ({{ a.currency }})
              </NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="crossCurrency" class="space-y-2">
            <Label for="tx-to-amount">Amount received ({{ toAccount?.currency }})</Label>
            <Input id="tx-to-amount" v-model="toAmountText" inputmode="decimal" autocomplete="off" class="tabular-nums" />
          </div>
          <div class="space-y-2">
            <Label for="tx-date">Date</Label>
            <Input id="tx-date" v-model="date" type="date" required />
          </div>
          <div class="space-y-2">
            <Label for="tx-payee">Payee</Label>
            <Input id="tx-payee" v-model="payeeName" list="tx-payees" autocomplete="off" placeholder="Shop, person or company" />
            <datalist id="tx-payees">
              <option v-for="p in ledger.payees" :key="p.id" :value="p.name" />
            </datalist>
          </div>
          <div v-if="(kind !== 'transfer' && !splitOn) || transferCategory" class="space-y-2">
            <Label for="tx-category">Category</Label>
            <CategorySelect
              id="tx-category"
              :model-value="categoryId"
              :kind="kind === 'income' ? 'income' : kind === 'expense' ? 'expense' : undefined"
              @update:model-value="chooseCategory"
            />
          </div>
          <div class="space-y-2">
            <Label for="tx-cleared">Status</Label>
            <NativeSelect id="tx-cleared" v-model="cleared" class="w-full">
              <NativeSelectOption v-for="(label, value) in CLEARED_LABEL" :key="value" :value="value">{{ label }}</NativeSelectOption>
            </NativeSelect>
          </div>
        </div>

        <div v-if="kind !== 'transfer'" class="space-y-3">
          <Button type="button" variant="outline" size="sm" :aria-pressed="splitOn" @click="toggleSplit">
            <SplitIcon aria-hidden="true" />
            {{ splitOn ? 'Remove split' : 'Split across categories' }}
          </Button>
          <fieldset v-if="splitOn" class="space-y-3 rounded-lg border p-3">
            <legend class="px-1 text-sm font-medium">Parts</legend>
            <div v-for="(part, i) in parts" :key="i" class="grid grid-cols-[1fr_auto] gap-2 sm:grid-cols-[7rem_1fr_auto]">
              <Input v-model="part.amount" inputmode="decimal" :aria-label="`Part ${i + 1} amount`" class="tabular-nums" />
              <CategorySelect
                v-model="part.categoryId"
                :kind="kind === 'income' ? 'income' : 'expense'"
                :aria-label="`Part ${i + 1} category`"
                class="col-span-2 row-start-2 sm:col-span-1 sm:row-start-auto"
              />
              <Button
                type="button"
                variant="ghost"
                size="icon"
                :disabled="parts.length <= 2"
                :aria-label="`Remove part ${i + 1}`"
                class="col-start-2 row-start-1 sm:col-start-auto sm:row-start-auto"
                @click="parts.splice(i, 1)"
              >
                <XIcon aria-hidden="true" />
              </Button>
              <Input v-model="part.notes" :aria-label="`Part ${i + 1} note`" placeholder="Note (optional)" class="col-span-2 sm:col-span-3" />
            </div>
            <div class="flex flex-wrap items-center justify-between gap-2">
              <Button type="button" variant="ghost" size="sm" :disabled="parts.length >= 100" @click="parts.push({ amount: '', categoryId: '', notes: '' })">
                <PlusIcon aria-hidden="true" /> Add part
              </Button>
              <p class="text-sm tabular-nums" :class="remaining === 0 ? 'text-muted-foreground' : 'text-destructive'" aria-live="polite">
                <template v-if="remaining === null">Check the part amounts</template>
                <template v-else-if="remaining === 0">Parts add up</template>
                <template v-else>{{ remaining > 0 ? 'Left to assign' : 'Over by' }} {{ formatMoney(Math.abs(remaining), currency, decimals) }}</template>
              </p>
            </div>
          </fieldset>
        </div>

        <div class="space-y-2">
          <Label for="tx-notes">Notes</Label>
          <Textarea id="tx-notes" v-model="notes" rows="2" maxlength="2000" />
        </div>

        <div v-if="ledger.tags.length" class="space-y-2">
          <span id="tx-tags" class="text-sm font-medium">Tags</span>
          <div class="flex flex-wrap gap-2" role="group" aria-labelledby="tx-tags">
            <button
              v-for="t in ledger.tags"
              :key="t.id"
              type="button"
              class="rounded-full border px-3 py-1 text-sm transition-colors"
              :class="tagIds.includes(t.id) ? 'bg-primary text-primary-foreground border-primary' : 'hover:bg-muted'"
              :aria-pressed="tagIds.includes(t.id)"
              @click="toggleTag(t.id)"
            >
              {{ t.name }}
            </button>
          </div>
        </div>

        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </form>

      <DialogFooter class="gap-2 sm:justify-between">
        <Button v-if="editing" type="button" variant="ghost" class="text-destructive" :disabled="saving" @click="remove">
          <Trash2Icon aria-hidden="true" /> Delete
        </Button>
        <div class="flex gap-2 sm:ml-auto">
          <Button type="button" variant="ghost" :disabled="saving" @click="emit('update:open', false)">Cancel</Button>
          <Button type="submit" form="transaction-form" :disabled="saving">
            <Spinner v-if="saving" class="size-4" />
            Save
          </Button>
        </div>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
