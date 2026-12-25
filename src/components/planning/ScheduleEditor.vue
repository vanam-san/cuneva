<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { describeFrequency, Recurrence } from '@/lib/recurrence'
import { dayLabel, minorToPad, parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type Frequency, type FrequencyUnit, type Schedule, type ScheduleInput } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

/**
 * Create or edit a schedule: a bill, an income or a transfer that recurs. Shows the next dates
 * as you type, so a "31st" or a weekend shift can be checked before saving.
 */
const props = defineProps<{ open: boolean; schedule: Schedule | null }>()
const emit = defineEmits<{ 'update:open': [value: boolean]; saved: [schedule: Schedule] }>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const settings = useSettingsStore()
const today = todayIso()

type Kind = 'expense' | 'income' | 'transfer'
type DayChoice = 'start' | 'last' | 'pick'
type EndChoice = 'never' | 'date' | 'count'

const name = ref('')
const kind = ref<Kind>('expense')
const amountText = ref('')
const accountId = ref('')
const toAccountId = ref('')
const payeeId = ref('')
const categoryId = ref('')
const notes = ref('')
const unit = ref<FrequencyUnit>('month')
const interval = ref(1)
const dayChoice = ref<DayChoice>('start')
const pickedDay = ref(1)
const weekend = ref<'' | 'before' | 'after'>('')
const startDate = ref(today)
const endChoice = ref<EndChoice>('never')
const endDate = ref('')
const count = ref(12)
const autoPost = ref(false)
const active = ref(true)
const saving = ref(false)
const error = ref<string | null>(null)

const currency = computed(() => ledger.accountCurrency(accountId.value))
const decimals = computed(() => ledger.decimals(currency.value))

watch(
  () => props.open,
  (open) => {
    if (!open) return
    const s = props.schedule
    const first = ledger.openAccounts[0]?.id ?? ''
    name.value = s?.name ?? ''
    kind.value = s?.transferAccountId ? 'transfer' : s && s.amount > 0 ? 'income' : 'expense'
    accountId.value = s?.accountId ?? first
    toAccountId.value = s?.transferAccountId ?? ledger.openAccounts.find((a) => a.id !== accountId.value)?.id ?? ''
    amountText.value = s ? minorToPad(s.amount, ledger.decimals(ledger.accountCurrency(s.accountId))) : ''
    payeeId.value = s?.payeeId ?? ''
    categoryId.value = s?.categoryId ?? ''
    notes.value = s?.notes ?? ''
    unit.value = s?.frequency.unit ?? 'month'
    interval.value = s?.frequency.interval ?? 1
    const md = s?.frequency.monthDay
    dayChoice.value = md === undefined ? 'start' : md === -1 ? 'last' : 'pick'
    pickedDay.value = md && md > 0 ? md : 1
    weekend.value = s?.frequency.weekend ?? ''
    startDate.value = s?.startDate ?? today
    endChoice.value = s?.endDate ? 'date' : 'never'
    endDate.value = s?.endDate ?? ''
    count.value = 12
    autoPost.value = s?.autoPost ?? false
    active.value = s?.active ?? true
    error.value = null
  },
  { immediate: true },
)

const usesMonthDay = computed(() => unit.value === 'month' || unit.value === 'year')

const frequency = computed<Frequency>(() => {
  const f: Frequency = { unit: unit.value, interval: Math.max(1, Math.trunc(interval.value || 1)) }
  if (usesMonthDay.value && dayChoice.value === 'last') f.monthDay = -1
  if (usesMonthDay.value && dayChoice.value === 'pick') f.monthDay = Math.min(31, Math.max(1, Math.trunc(pickedDay.value || 1)))
  if (unit.value !== 'day' && weekend.value) f.weekend = weekend.value
  return f
})

const validStart = computed(() => /^\d{4}-\d{2}-\d{2}$/.test(startDate.value))

/** "For N payments" becomes the date of the N-th payment. */
const end = computed<string | null>(() => {
  if (endChoice.value === 'date') return endDate.value || null
  if (endChoice.value === 'count' && validStart.value) return new Recurrence(frequency.value, startDate.value).nthDate(Math.max(1, Math.trunc(count.value || 1)))
  return null
})

const nextDates = computed(() => {
  if (!validStart.value) return []
  const r = new Recurrence(frequency.value, startDate.value, end.value)
  return r.first(4).map((d) => ({ date: d, due: r.due(d) }))
})

function amount(): number {
  const v = parseAmountInput(amountText.value, decimals.value)
  if (v <= 0) throw new Error('enter an amount above zero, without a sign')
  return kind.value === 'income' ? v : -v
}

function input(): ScheduleInput {
  const transfer = kind.value === 'transfer'
  return {
    name: name.value,
    accountId: accountId.value,
    transferAccountId: transfer ? toAccountId.value || null : null,
    amount: amount(),
    payeeId: transfer ? null : payeeId.value || null,
    categoryId: transfer ? null : categoryId.value || null,
    notes: notes.value,
    frequency: frequency.value,
    startDate: startDate.value,
    endDate: end.value,
    autoPost: autoPost.value,
    active: active.value,
  }
}

async function save() {
  saving.value = true
  error.value = null
  try {
    const value = input()
    const saved = props.schedule ? await api.scheduleUpdate(props.schedule.id, value) : await api.scheduleCreate(value)
    emit('saved', saved)
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

const canSave = computed(() => !!name.value.trim() && !!accountId.value && !!amountText.value.trim() && validStart.value && (kind.value !== 'transfer' || !!toAccountId.value))
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !saving && emit('update:open', o)">
    <DialogContent class="max-h-[90dvh] overflow-y-auto sm:max-w-xl">
      <DialogHeader>
        <DialogTitle>{{ schedule ? 'Edit schedule' : 'Add schedule' }}</DialogTitle>
        <DialogDescription>A bill, income or transfer that repeats. Cuneva lists it when it is due and can post it for you.</DialogDescription>
      </DialogHeader>

      <form id="schedule-form" class="space-y-5" novalidate @submit.prevent="save">
        <ToggleGroup v-model="kind" type="single" variant="outline" aria-label="Type" class="w-full">
          <ToggleGroupItem value="expense" class="flex-1">Bill</ToggleGroupItem>
          <ToggleGroupItem value="income" class="flex-1">Income</ToggleGroupItem>
          <ToggleGroupItem value="transfer" class="flex-1" :disabled="ledger.openAccounts.length < 2">Transfer</ToggleGroupItem>
        </ToggleGroup>

        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div class="space-y-2">
            <Label for="schedule-name">Name</Label>
            <Input id="schedule-name" v-model="name" maxlength="100" autocomplete="off" placeholder="Rent" required />
          </div>
          <div class="space-y-2">
            <Label for="schedule-amount">Amount ({{ currency }})</Label>
            <Input id="schedule-amount" v-model="amountText" inputmode="decimal" autocomplete="off" placeholder="25000" required />
          </div>
          <div class="space-y-2">
            <Label for="schedule-account">{{ kind === 'transfer' ? 'From account' : 'Account' }}</Label>
            <NativeSelect id="schedule-account" v-model="accountId" class="w-full">
              <NativeSelectOption v-for="a in ledger.openAccounts" :key="a.id" :value="a.id">{{ a.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="kind === 'transfer'" class="space-y-2">
            <Label for="schedule-to">To account</Label>
            <NativeSelect id="schedule-to" v-model="toAccountId" class="w-full">
              <NativeSelectOption v-for="a in ledger.openAccounts.filter((x) => x.id !== accountId)" :key="a.id" :value="a.id">{{ a.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <template v-else>
            <div class="space-y-2">
              <Label for="schedule-payee">Payee</Label>
              <NativeSelect id="schedule-payee" v-model="payeeId" class="w-full">
                <NativeSelectOption value="">No payee</NativeSelectOption>
                <NativeSelectOption v-for="p in ledger.payees" :key="p.id" :value="p.id">{{ p.name }}</NativeSelectOption>
              </NativeSelect>
            </div>
            <div class="space-y-2">
              <Label for="schedule-category">Category</Label>
              <CategorySelect id="schedule-category" v-model="categoryId" :kind="kind === 'income' ? 'income' : 'expense'" none-label="No category (rules may fill it)" />
            </div>
          </template>
        </div>

        <fieldset class="space-y-3">
          <legend class="mb-2 text-sm font-medium">Repeats</legend>
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-sm">Every</span>
            <Input v-model.number="interval" type="number" min="1" max="366" class="h-9 w-20" aria-label="Every how many" />
            <NativeSelect v-model="unit" aria-label="Unit" class="h-9 w-auto">
              <NativeSelectOption value="day">day(s)</NativeSelectOption>
              <NativeSelectOption value="week">week(s)</NativeSelectOption>
              <NativeSelectOption value="month">month(s)</NativeSelectOption>
              <NativeSelectOption value="year">year(s)</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="usesMonthDay" class="flex flex-wrap items-center gap-2">
            <span class="text-sm">On</span>
            <NativeSelect v-model="dayChoice" aria-label="Day of the month" class="h-9 w-auto">
              <NativeSelectOption value="start">the start date's day</NativeSelectOption>
              <NativeSelectOption value="pick">day…</NativeSelectOption>
              <NativeSelectOption value="last">the last day</NativeSelectOption>
            </NativeSelect>
            <Input v-if="dayChoice === 'pick'" v-model.number="pickedDay" type="number" min="1" max="31" class="h-9 w-20" aria-label="Day" />
          </div>
          <p v-if="usesMonthDay && (dayChoice === 'pick' ? pickedDay > 28 : +startDate.slice(8, 10) > 28) && dayChoice !== 'last'" class="text-muted-foreground text-xs">
            In shorter months it falls on the last day.
          </p>
          <div v-if="unit !== 'day'" class="space-y-2">
            <Label for="schedule-weekend">On a weekend</Label>
            <NativeSelect id="schedule-weekend" v-model="weekend" class="w-full">
              <NativeSelectOption value="">Keep the date</NativeSelectOption>
              <NativeSelectOption value="before">Move to the Friday before</NativeSelectOption>
              <NativeSelectOption value="after">Move to the Monday after</NativeSelectOption>
            </NativeSelect>
          </div>
        </fieldset>

        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div class="space-y-2">
            <Label for="schedule-start">First date</Label>
            <Input id="schedule-start" v-model="startDate" type="date" required />
          </div>
          <div class="space-y-2">
            <Label for="schedule-end">Ends</Label>
            <NativeSelect id="schedule-end" v-model="endChoice" class="w-full">
              <NativeSelectOption value="never">Never</NativeSelectOption>
              <NativeSelectOption value="date">On a date</NativeSelectOption>
              <NativeSelectOption value="count">After a number of payments</NativeSelectOption>
            </NativeSelect>
            <Input v-if="endChoice === 'date'" v-model="endDate" type="date" :min="startDate" aria-label="End date" />
            <div v-else-if="endChoice === 'count'" class="flex items-center gap-2">
              <Input v-model.number="count" type="number" min="1" max="1000" class="w-24" aria-label="Number of payments" />
              <span class="text-muted-foreground text-xs">{{ end ? `last on ${dayLabel(end, today, settings.locale)}` : '' }}</span>
            </div>
          </div>
        </div>

        <div class="rounded-lg border p-3 text-sm" role="status" aria-live="polite">
          <p class="font-medium">{{ describeFrequency(frequency, startDate) }}</p>
          <p v-if="nextDates.length" class="text-muted-foreground mt-1">
            First dates:
            <template v-for="(d, i) in nextDates" :key="d.date">{{ i ? ', ' : '' }}{{ dayLabel(d.due, today, settings.locale) }}<template v-if="d.due !== d.date"> (moved from {{ dayLabel(d.date, today, settings.locale) }})</template></template>
          </p>
          <p v-else-if="validStart" class="text-destructive mt-1">No dates: the end is before the first date.</p>
        </div>

        <div class="space-y-2">
          <Label for="schedule-notes">Notes</Label>
          <Input id="schedule-notes" v-model="notes" maxlength="1000" autocomplete="off" />
        </div>

        <div class="space-y-3">
          <div class="flex items-start justify-between gap-4">
            <div>
              <Label for="schedule-auto">Post automatically</Label>
              <p class="text-muted-foreground text-xs">When you open Cuneva on or after the due date, it is added as cleared. Best for fixed amounts such as rent or a SIP.</p>
            </div>
            <Switch id="schedule-auto" v-model="autoPost" />
          </div>
          <div class="flex items-start justify-between gap-4">
            <div>
              <Label for="schedule-active">Active</Label>
              <p class="text-muted-foreground text-xs">A paused schedule is not listed, posted or alerted.</p>
            </div>
            <Switch id="schedule-active" v-model="active" />
          </div>
        </div>

        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </form>
      <DialogFooter>
        <Button variant="ghost" :disabled="saving" @click="emit('update:open', false)">Cancel</Button>
        <Button type="submit" form="schedule-form" :disabled="saving || !canSave">
          <Spinner v-if="saving" class="size-4" />
          Save
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
