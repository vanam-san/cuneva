<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Spinner } from '@/components/ui/spinner'
import { dayLabel, minorToPad, parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type Occurrence } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

/**
 * "Post now": the scheduled transaction, filled in, to check before saving. The amount (a bill
 * that varies), the date and the notes can be changed; nothing is saved until Post is tapped.
 */
const props = defineProps<{ open: boolean; item: Occurrence | null }>()
const emit = defineEmits<{ 'update:open': [value: boolean]; posted: [] }>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const settings = useSettingsStore()
const today = todayIso()

const date = ref('')
const amountText = ref('')
const notes = ref('')
const saving = ref(false)
const error = ref<string | null>(null)

const currency = computed(() => (props.item ? ledger.accountCurrency(props.item.accountId) : ledger.baseCurrency))
const decimals = computed(() => ledger.decimals(currency.value))

watch(
  () => props.open,
  (open) => {
    if (!open || !props.item) return
    // Post on the due date, unless that is still ahead.
    date.value = props.item.dueDate <= today ? props.item.dueDate : today
    amountText.value = minorToPad(props.item.amount, decimals.value)
    notes.value = ''
    error.value = null
  },
  { immediate: true },
)

async function post() {
  const item = props.item
  if (!item) return
  saving.value = true
  error.value = null
  try {
    const v = parseAmountInput(amountText.value, decimals.value)
    if (v <= 0) throw new Error('enter an amount above zero, without a sign')
    const amount = item.amount < 0 ? -v : v
    await api.schedulePost(item.scheduleId, item.date, { date: date.value, amount, notes: notes.value || undefined })
    await ledger.changed()
    emit('posted')
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

const what = computed(() => {
  const i = props.item
  if (!i) return ''
  if (i.transferAccountId) return `Transfer from ${ledger.accountById.get(i.accountId)?.name ?? '—'} to ${ledger.accountById.get(i.transferAccountId)?.name ?? '—'}`
  const parts = [ledger.accountById.get(i.accountId)?.name, i.payeeId ? ledger.payeeById.get(i.payeeId)?.name : null, i.categoryId ? ledger.categoryById.get(i.categoryId)?.name : null]
  return parts.filter(Boolean).join(' · ')
})
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !saving && emit('update:open', o)">
    <DialogContent class="sm:max-w-sm">
      <DialogHeader>
        <DialogTitle>Post “{{ item?.name }}”</DialogTitle>
        <DialogDescription>
          Due {{ item ? dayLabel(item.dueDate, today, settings.locale) : '' }}. {{ what }}. It is added as uncleared.
        </DialogDescription>
      </DialogHeader>
      <form id="post-form" class="space-y-4" novalidate @submit.prevent="post">
        <div class="space-y-2">
          <Label for="post-amount">Amount ({{ currency }}){{ item && item.amount < 0 ? ', paid' : ', received' }}</Label>
          <Input id="post-amount" v-model="amountText" inputmode="decimal" autocomplete="off" required />
        </div>
        <div class="space-y-2">
          <Label for="post-date">Date</Label>
          <Input id="post-date" v-model="date" type="date" required />
        </div>
        <div class="space-y-2">
          <Label for="post-notes">Notes</Label>
          <Input id="post-notes" v-model="notes" maxlength="1000" autocomplete="off" placeholder="From the schedule if left empty" />
        </div>
        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </form>
      <DialogFooter>
        <Button variant="ghost" :disabled="saving" @click="emit('update:open', false)">Cancel</Button>
        <Button type="submit" form="post-form" :disabled="saving || !amountText.trim() || !date">
          <Spinner v-if="saving" class="size-4" />
          Post
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
