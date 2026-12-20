<script setup lang="ts">
import { RepeatIcon } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import { minorToPad, parseAmountInput } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type MonthlyBudgetMonth } from '@/services/ledger'
import { formatMoney } from '@/stores/ledger'

/**
 * The optional overall monthly budget (PROJECT_SHEET D27): one amount a month for all spending,
 * plus what was left the month before. An overspend is not carried. Off until set.
 */
const props = defineProps<{
  month: string
  monthLabel: string
  monthly: MonthlyBudgetMonth | null
  currency: string
  decimals: number
  loading: boolean
}>()
const emit = defineEmits<{ changed: [] }>()

const api = ledgerBackend()
const editing = ref(false)
const draft = ref('')
const draftError = ref<string | null>(null)
const saving = ref(false)

watch(
  () => props.month,
  () => (editing.value = false),
)

const money = (minor: number) => formatMoney(minor, props.currency, props.decimals)
const spentPct = computed(() => {
  const m = props.monthly
  if (!m || m.available <= 0) return null
  return Math.max(0, Math.min(100, Math.round((m.spent / m.available) * 100)))
})
const over = computed(() => !!props.monthly && props.monthly.left < 0)

function startEdit() {
  editing.value = true
  draft.value = props.monthly ? minorToPad(props.monthly.amount, props.decimals) : ''
  draftError.value = null
}

async function save(amount: number | null) {
  saving.value = true
  try {
    await api.budgetMonthlySet(props.month, amount)
    editing.value = false
    emit('changed')
    toast.success(amount ? `Monthly budget set from ${props.monthLabel}` : `Monthly budget turned off from ${props.monthLabel}`)
  } catch (e) {
    draftError.value = errorMessage(e)
    if (!editing.value) toast.error('Could not change the monthly budget', { description: errorMessage(e) })
  } finally {
    saving.value = false
  }
}

async function submit() {
  draftError.value = null
  let amount: number
  try {
    amount = draft.value.trim() ? parseAmountInput(draft.value, props.decimals) : 0
  } catch (e) {
    draftError.value = errorMessage(e)
    return
  }
  if (amount < 0) {
    draftError.value = 'Enter an amount of zero or more.'
    return
  }
  await save(amount || null)
}
</script>

<template>
  <Card>
    <CardHeader class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
      <div class="space-y-1.5">
        <CardTitle class="flex items-center gap-2 text-base"><RepeatIcon class="size-4" aria-hidden="true" /> Monthly budget</CardTitle>
        <CardDescription>Optional: one amount a month for all spending. What is left is added to next month; an overspend is not carried.</CardDescription>
      </div>
      <div v-if="!editing && !loading" class="flex shrink-0 flex-wrap gap-2 sm:justify-end">
        <Button size="sm" :variant="monthly ? 'outline' : 'default'" @click="startEdit">{{ monthly ? 'Change' : 'Set' }}</Button>
        <Button v-if="monthly" size="sm" variant="ghost" :disabled="saving" @click="save(null)">Turn off</Button>
      </div>
    </CardHeader>
    <CardContent class="space-y-3">
      <Skeleton v-if="loading" class="h-14 w-full" />
      <form v-else-if="editing" class="space-y-2" @submit.prevent="submit">
        <div class="flex flex-wrap items-end gap-2">
          <div class="min-w-0 flex-1 space-y-1">
            <Label for="monthly-budget-amount">Amount each month from {{ monthLabel }} ({{ currency }})</Label>
            <Input id="monthly-budget-amount" v-model="draft" inputmode="decimal" autocomplete="off" class="tabular-nums" />
          </div>
          <Button type="submit" :disabled="saving">Save</Button>
          <Button type="button" variant="ghost" @click="editing = false">Cancel</Button>
        </div>
        <p class="text-muted-foreground text-xs">Earlier months keep their amount. Leave it empty or enter 0 to turn the monthly budget off.</p>
        <p v-if="draftError" class="text-destructive text-sm" role="alert">{{ draftError }}</p>
      </form>
      <p v-else-if="!monthly" class="text-muted-foreground text-sm">No monthly budget in {{ monthLabel }}.</p>
      <template v-else>
        <div>
          <div class="flex flex-wrap justify-between gap-x-4 text-sm tabular-nums">
            <span>{{ money(monthly.spent) }} spent</span>
            <span class="text-muted-foreground">of {{ money(monthly.available) }}</span>
          </div>
          <Progress
            v-if="spentPct !== null"
            :model-value="spentPct"
            class="mt-2"
            :class="over ? '[&>*]:bg-destructive' : spentPct >= 80 ? '[&>*]:bg-amber-500' : ''"
            :aria-label="`${spentPct}% of the monthly budget spent`"
          />
        </div>
        <dl class="grid grid-cols-2 gap-2 text-sm sm:grid-cols-4">
          <div><dt class="text-muted-foreground text-xs">Each month</dt><dd class="tabular-nums">{{ money(monthly.amount) }}</dd></div>
          <div><dt class="text-muted-foreground text-xs">Carried in</dt><dd class="tabular-nums">{{ money(monthly.carried) }}</dd></div>
          <div><dt class="text-muted-foreground text-xs">Available</dt><dd class="tabular-nums">{{ money(monthly.available) }}</dd></div>
          <div>
            <dt class="text-muted-foreground text-xs">{{ over ? 'Over by' : 'Left' }}</dt>
            <dd class="font-medium tabular-nums" :class="over ? 'text-destructive' : 'text-success'">{{ money(Math.abs(monthly.left)) }}</dd>
          </div>
        </dl>
        <p class="text-muted-foreground text-xs">
          {{
            over
              ? 'Next month starts again from its amount: the overspend is not carried.'
              : monthly.left > 0
                ? `${money(monthly.left)} will be added to next month.`
                : 'Nothing is left to add to next month.'
          }}
        </p>
      </template>
    </CardContent>
  </Card>
</template>
