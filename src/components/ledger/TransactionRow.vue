<script setup lang="ts">
import { ArrowLeftRightIcon, CircleCheckIcon, LockIcon, SplitIcon } from '@lucide/vue'
import { computed } from 'vue'
import { Checkbox } from '@/components/ui/checkbox'
import type { Transaction } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

/** One transaction as a card in the register. */
const props = defineProps<{
  tx: Transaction
  /** Show the account name (the register spans several accounts). */
  showAccount: boolean
  selectable: boolean
  selected: boolean
}>()
const emit = defineEmits<{ open: [tx: Transaction]; toggle: [tx: Transaction] }>()

const ledger = useLedgerStore()

const currency = computed(() => ledger.accountCurrency(props.tx.accountId))
const amount = computed(() => formatMoney(props.tx.amount, currency.value, ledger.decimals(currency.value)))
const account = computed(() => ledger.accountById.get(props.tx.accountId)?.name ?? '')
const otherAccount = computed(() => (props.tx.transferAccountId ? (ledger.accountById.get(props.tx.transferAccountId)?.name ?? 'another account') : ''))

const title = computed(() => {
  const payee = props.tx.payeeId ? ledger.payeeById.get(props.tx.payeeId)?.name : undefined
  if (payee) return payee
  if (props.tx.transferId) return props.tx.amount < 0 ? `Transfer to ${otherAccount.value}` : `Transfer from ${otherAccount.value}`
  return props.tx.notes.split('\n')[0] || 'No payee'
})

const detail = computed(() => {
  const t = props.tx
  if (t.splits.length) {
    const names = [...new Set(t.splits.map((s) => (s.categoryId ? ledger.categoryById.get(s.categoryId)?.name : 'Uncategorized')))]
    return `Split: ${names.join(', ')}`
  }
  if (t.transferId) return t.payeeId ? (t.amount < 0 ? `Transfer to ${otherAccount.value}` : `Transfer from ${otherAccount.value}`) : (t.categoryId ? ledger.categoryById.get(t.categoryId)?.name ?? '' : '')
  return t.categoryId ? (ledger.categoryById.get(t.categoryId)?.name ?? '') : 'Uncategorized'
})

const tags = computed(() => props.tx.tagIds.map((id) => ledger.tagById.get(id)?.name).filter(Boolean))
/** The line under the title. A transfer has no category, so only the parts that exist are joined. */
const summary = computed(() =>
  [detail.value, props.showAccount ? account.value : '', tags.value.length ? `#${tags.value.join(' #')}` : ''].filter(Boolean).join(' · '),
)
const label = computed(() => `${title.value}, ${amount.value}, ${props.tx.date}${props.tx.cleared !== 'uncleared' ? `, ${props.tx.cleared}` : ''}`)

function activate() {
  if (props.selectable) emit('toggle', props.tx)
  else emit('open', props.tx)
}
</script>

<template>
  <div
    class="bg-card hover:bg-muted/50 flex h-full min-h-16 cursor-pointer items-center gap-3 rounded-lg border px-3 py-2 transition-colors"
    :class="selected ? 'border-primary ring-primary/30 ring-2' : ''"
    role="button"
    tabindex="0"
    :aria-label="label"
    :aria-pressed="selectable ? selected : undefined"
    @click="activate"
    @keydown.enter.prevent="activate"
    @keydown.space.prevent="activate"
  >
    <Checkbox v-if="selectable" :model-value="selected" tabindex="-1" aria-hidden="true" class="pointer-events-none" />
    <div
      v-else
      class="bg-muted text-muted-foreground grid size-9 shrink-0 place-items-center rounded-full"
      aria-hidden="true"
    >
      <ArrowLeftRightIcon v-if="tx.transferId" class="size-4" />
      <SplitIcon v-else-if="tx.splits.length" class="size-4" />
      <span v-else class="text-sm font-semibold">{{ title.slice(0, 1).toUpperCase() }}</span>
    </div>
    <div class="min-w-0 flex-1">
      <p class="truncate text-sm font-medium">{{ title }}</p>
      <p class="text-muted-foreground truncate text-xs">{{ summary }}</p>
    </div>
    <div class="flex shrink-0 flex-col items-end gap-0.5">
      <span class="text-sm font-semibold tabular-nums" :class="tx.amount > 0 ? 'text-emerald-600 dark:text-emerald-400' : ''">{{ amount }}</span>
      <span v-if="tx.cleared === 'reconciled'" class="text-muted-foreground flex items-center gap-1 text-xs">
        <LockIcon class="size-3" aria-hidden="true" /> Reconciled
      </span>
      <span v-else-if="tx.cleared === 'cleared'" class="text-muted-foreground flex items-center gap-1 text-xs">
        <CircleCheckIcon class="size-3" aria-hidden="true" /> Cleared
      </span>
    </div>
  </div>
</template>
