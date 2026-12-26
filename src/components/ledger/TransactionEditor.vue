<script setup lang="ts">
import { GlobeIcon, PlusIcon, SplitIcon, Trash2Icon, XIcon } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import AmountPad from '@/components/ledger/AmountPad.vue'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import PayeeInput from '@/components/ledger/PayeeInput.vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Textarea } from '@/components/ui/textarea'
import { useConfirm } from '@/composables/useConfirm'
import { convertMinor, normalizeRate } from '@/lib/money'
import { minorToPad, padToMinor, parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type ClearedState, type RateInEffect, type Transaction } from '@/services/ledger'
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
  /** Account preselected for a new transaction; without it, the default account from Settings. */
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
const cleared = ref<ClearedState>('cleared')
const tagIds = ref<string[]>([])
const splitOn = ref(false)
const parts = ref<Part[]>([])
const saving = ref(false)
const error = ref<string | null>(null)

/** Paid in another currency than the account's: the amount is entered in that currency. */
const foreignOn = ref(false)
const foreignCurrency = ref('')
/** The rate typed or prefilled: account-currency units for 1 unit of the foreign currency. */
const rateText = ref('')
const rateTouched = ref(false)
const rateNote = ref<RateInEffect | null>(null)
/** Transfers between currencies: the rate, kept in step with the amount received. */
const transferRateText = ref('')
const transferRateTouched = ref(false)

const editing = computed(() => props.transaction ?? null)
const reconciled = computed(() => editing.value?.cleared === 'reconciled')

const fromAccount = computed(() => ledger.accountById.get(accountId.value))
const toAccount = computed(() => ledger.accountById.get(toAccountId.value))
const currency = computed(() => fromAccount.value?.currency ?? ledger.baseCurrency)
const decimals = computed(() => ledger.decimals(currency.value))
const payeeNames = computed(() => ledger.payees.map((p) => p.name))
const crossCurrency = computed(() => kind.value === 'transfer' && !!toAccount.value && toAccount.value.currency !== currency.value)
const foreignChoices = computed(() => ledger.enabledCurrencies.filter((c) => c.code !== currency.value))
const useForeign = computed(() => foreignOn.value && kind.value !== 'transfer' && !!foreignCurrency.value)
/** The currency the amount is typed in. */
const entryCurrency = computed(() => (useForeign.value ? foreignCurrency.value : currency.value))
const entryDecimals = computed(() => ledger.decimals(entryCurrency.value))

function rateOf(text: string): string | null {
  try {
    return text.trim() ? normalizeRate(text) : null
  } catch {
    return null
  }
}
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

/** The amount as typed (in the entry currency), always positive; null when it cannot be read. */
const entered = computed<number | null>(() => {
  if (props.quick && !editing.value) {
    try {
      return padToMinor(pad.value, entryDecimals.value)
    } catch {
      return null
    }
  }
  return amountOf(amountText.value, entryDecimals.value)
})

/** The amount in the account's currency, always positive; null when it cannot be worked out. */
const magnitude = computed<number | null>(() => {
  if (!useForeign.value) return entered.value
  const rate = rateOf(rateText.value)
  if (entered.value === null || !rate) return null
  try {
    return convertMinor(entered.value, entryDecimals.value, decimals.value, rate)
  } catch {
    return null
  }
})

/** Transfers between currencies: what the rate gives on the receiving side. */
const transferReceived = computed<number | null>(() => {
  const rate = rateOf(transferRateText.value)
  if (!crossCurrency.value || !rate || !magnitude.value) return null
  try {
    return convertMinor(magnitude.value, decimals.value, ledger.decimals(toAccount.value!.currency), rate)
  } catch {
    return null
  }
})

const partsTotal = computed(() => parts.value.reduce<number | null>((sum, p) => {
  const a = amountOf(p.amount)
  return sum === null || a === null ? null : sum + a
}, 0))
const remaining = computed(() => (magnitude.value === null || partsTotal.value === null ? null : magnitude.value - partsTotal.value))

function reset() {
  error.value = null
  categoryTouched.value = false
  foreignOn.value = false
  foreignCurrency.value = ''
  rateText.value = ''
  rateTouched.value = false
  rateNote.value = null
  transferRateText.value = ''
  transferRateTouched.value = false
  const tx = editing.value
  const firstAccount = props.defaultAccountId ?? ledger.defaultAccountId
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
    cleared.value = 'cleared'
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
    if (tx.foreign) {
      foreignOn.value = true
      foreignCurrency.value = tx.foreign.currency
      rateText.value = tx.foreign.rate
      rateTouched.value = true
      amountText.value = minorToPad(tx.foreign.amount, ledger.decimals(tx.foreign.currency))
    }
  }
}

/** Fill in the rate in effect on the date (saved, inverted or through the base currency). */
let rateLookup = 0
async function prefillRate(from: string, to: string, target: 'foreign' | 'transfer') {
  const ticket = ++rateLookup
  try {
    const found = from && to && from !== to ? await api.rateInEffect(from, to, date.value) : null
    if (ticket !== rateLookup) return
    if (target === 'foreign') {
      rateNote.value = found
      if (!rateTouched.value) rateText.value = found?.rate ?? ''
    } else if (!transferRateTouched.value) {
      transferRateText.value = found?.rate ?? ''
      if (found) toAmountText.value = ''
    }
  } catch {
    // Only a convenience: the rate can be typed.
  }
}

watch([foreignOn, foreignCurrency, currency, date], () => {
  if (useForeign.value) void prefillRate(foreignCurrency.value, currency.value, 'foreign')
})
watch([crossCurrency, currency, () => toAccount.value?.currency, date], () => {
  if (crossCurrency.value && !editing.value) void prefillRate(currency.value, toAccount.value!.currency, 'transfer')
})

function toggleForeign() {
  foreignOn.value = !foreignOn.value
  if (foreignOn.value && !foreignCurrency.value) foreignCurrency.value = foreignChoices.value[0]?.code ?? ''
  if (!foreignOn.value) {
    rateTouched.value = false
    rateNote.value = null
  }
}

function typeRate(text: string) {
  rateText.value = text
  rateTouched.value = true
}

function typeTransferRate(text: string) {
  transferRateText.value = text
  transferRateTouched.value = true
  toAmountText.value = ''
}

function typeReceived(text: string) {
  toAmountText.value = text
  // An amount received typed by hand wins: no rate is saved with it.
  transferRateText.value = ''
  transferRateTouched.value = true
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
    // The receiving side keeps the rate the transfer was made with.
    const receiving = outgoing ? other : tx
    if (receiving.foreign) {
      transferRateText.value = receiving.foreign.rate
      transferRateTouched.value = true
    }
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
  if (useForeign.value && !rateOf(rateText.value)) return void (error.value = `Enter the rate: ${currency.value} for 1 ${foreignCurrency.value}, such as 83.20.`)
  if (amount === null) return void (error.value = `Enter the amount with at most ${entryDecimals.value} decimal places.`)
  if (amount === 0) return void (error.value = 'Enter an amount.')
  if (!accountId.value) return void (error.value = 'Choose an account.')
  saving.value = true
  try {
    const payeeId = await resolvePayee()
    const tx = editing.value
    if (kind.value === 'transfer') {
      if (!toAccountId.value || toAccountId.value === accountId.value) throw new Error('Choose two different accounts.')
      let toAmount: number | null = null
      let rate: string | null = null
      if (crossCurrency.value) {
        rate = rateOf(transferRateText.value)
        if (transferRateText.value.trim() && !rate) throw new Error('Enter the rate as a number such as 83.20, or clear it and enter the amount received.')
        toAmount = rate ? transferReceived.value : amountOf(toAmountText.value, ledger.decimals(toAccount.value!.currency))
        if (!toAmount) throw new Error(`Enter the rate or the amount received in ${toAccount.value!.currency}.`)
      }
      const input = {
        fromAccountId: accountId.value,
        toAccountId: toAccountId.value,
        date: date.value,
        amount,
        toAmount,
        rate,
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
        foreign: useForeign.value
          ? { amount: sign * (entered.value ?? 0), currency: foreignCurrency.value, rate: rateOf(rateText.value)! }
          : null,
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
          :decimals="entryDecimals"
          :currency="entryCurrency"
          :sign="kind === 'income' ? 'in' : 'out'"
        />
        <div v-else class="space-y-2">
          <Label for="tx-amount">Amount ({{ entryCurrency }})</Label>
          <Input id="tx-amount" v-model="amountText" inputmode="decimal" autocomplete="off" class="text-lg tabular-nums" />
        </div>

        <div v-if="kind !== 'transfer' && (foreignChoices.length || foreignOn)" class="space-y-3">
          <Button type="button" variant="outline" size="sm" :aria-pressed="foreignOn" @click="toggleForeign">
            <GlobeIcon aria-hidden="true" />
            {{ foreignOn ? `Paid in ${currency}` : 'Paid in another currency' }}
          </Button>
          <fieldset v-if="foreignOn" class="grid grid-cols-1 gap-3 rounded-lg border p-3 sm:grid-cols-2">
            <legend class="px-1 text-sm font-medium">Another currency</legend>
            <div class="space-y-1">
              <Label for="tx-foreign-currency">Currency</Label>
              <NativeSelect id="tx-foreign-currency" v-model="foreignCurrency" class="w-full">
                <NativeSelectOption v-for="c in foreignChoices" :key="c.code" :value="c.code">{{ c.code }} — {{ c.name }}</NativeSelectOption>
              </NativeSelect>
            </div>
            <div class="space-y-1">
              <Label for="tx-rate">{{ currency }} for 1 {{ foreignCurrency }}</Label>
              <Input
                id="tx-rate"
                :model-value="rateText"
                inputmode="decimal"
                autocomplete="off"
                class="tabular-nums"
                aria-describedby="tx-rate-hint"
                @update:model-value="(v) => typeRate(String(v))"
              />
            </div>
            <p id="tx-rate-hint" class="text-muted-foreground text-xs sm:col-span-2">
              <template v-if="rateNote && rateText === rateNote.rate">
                The rate in effect on {{ rateNote.date }}{{ rateNote.source === 'cross' ? `, worked out through ${ledger.baseCurrency}` : rateNote.source === 'inverse' ? ', turned round' : '' }}; you can change it.
              </template>
              <template v-else-if="!rateText">No rate saved on or before this date: type the rate from your bank or card statement.</template>
              <template v-else>The rate you typed is saved with this transaction only.</template>
            </p>
            <p class="text-sm tabular-nums sm:col-span-2" aria-live="polite">
              <template v-if="magnitude !== null && entered">
                {{ formatMoney(entered, entryCurrency, entryDecimals) }} = <strong>{{ formatMoney(magnitude, currency, decimals) }}</strong>
              </template>
              <template v-else>Enter the amount and the rate to see it in {{ currency }}.</template>
            </p>
          </fieldset>
        </div>

        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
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
            <Label for="tx-transfer-rate">{{ toAccount?.currency }} for 1 {{ currency }}</Label>
            <Input
              id="tx-transfer-rate"
              :model-value="transferRateText"
              inputmode="decimal"
              autocomplete="off"
              class="tabular-nums"
              placeholder="Rate, or the amount below"
              @update:model-value="(v) => typeTransferRate(String(v))"
            />
          </div>
          <div v-if="crossCurrency" class="space-y-2">
            <Label for="tx-to-amount">Amount received ({{ toAccount?.currency }})</Label>
            <Input
              id="tx-to-amount"
              :model-value="transferReceived !== null ? minorToPad(transferReceived, ledger.decimals(toAccount!.currency)) : toAmountText"
              inputmode="decimal"
              autocomplete="off"
              class="tabular-nums"
              aria-describedby="tx-to-amount-hint"
              @update:model-value="(v) => typeReceived(String(v))"
            />
            <p id="tx-to-amount-hint" class="text-muted-foreground text-xs">From the rate, or type what arrived; both sides are saved.</p>
          </div>
          <div class="space-y-2">
            <Label for="tx-date">Date</Label>
            <Input id="tx-date" v-model="date" type="date" required />
          </div>
          <div class="space-y-2">
            <Label for="tx-payee">Payee</Label>
            <PayeeInput id="tx-payee" v-model="payeeName" :suggestions="payeeNames" placeholder="Shop, person or company" />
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
            <div v-for="(part, i) in parts" :key="i" class="grid grid-cols-[minmax(0,1fr)_auto] gap-2 sm:grid-cols-[7rem_minmax(0,1fr)_auto]">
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
