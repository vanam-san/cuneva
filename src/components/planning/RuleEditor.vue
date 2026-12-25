<script setup lang="ts">
import { AlertTriangleIcon, PlusIcon, Trash2Icon } from '@lucide/vue'
import { useDebounceFn } from '@vueuse/core'
import { computed, ref, watch } from 'vue'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { minorToPad, parseAmountInput } from '@/lib/register'
import { AMOUNT_OP_LABEL, TEXT_OP_LABEL } from '@/lib/rules'
import { errorMessage } from '@/services/db'
import {
  ledgerBackend,
  type AmountOp,
  type MatchMode,
  type Rule,
  type RuleAction,
  type RuleCondition,
  type RuleInput,
  type RulePreview,
  type TextOp,
} from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

/**
 * Create or edit a rule. Conditions on the payee, notes, amount or account; actions set a
 * payee, a category and tags. While editing, it shows how many past transactions match and
 * warns when earlier rules already take every match.
 */
const props = defineProps<{ open: boolean; rule: Rule | null }>()
const emit = defineEmits<{ 'update:open': [value: boolean]; saved: [rule: Rule] }>()

const api = ledgerBackend()
const ledger = useLedgerStore()

type Field = 'payee' | 'notes' | 'amount' | 'account'
type Direction = 'expense' | 'income' | 'signed'
interface Row {
  key: number
  field: Field
  textOp: TextOp
  amountOp: AmountOp | 'between'
  text: string
  amount: string
  amountTo: string
  direction: Direction
  accountId: string
}

let nextKey = 0
const decimals = computed(() => ledger.decimals(ledger.baseCurrency))

function blankRow(field: Field = 'payee'): Row {
  return { key: nextKey++, field, textOp: 'contains', amountOp: 'gt', text: '', amount: '', amountTo: '', direction: 'expense', accountId: ledger.openAccounts[0]?.id ?? '' }
}

function toRow(c: RuleCondition): Row {
  const row = blankRow(c.field)
  if (c.field === 'payee' || c.field === 'notes') Object.assign(row, { textOp: c.op, text: c.value })
  if (c.field === 'amount') {
    row.amountOp = c.op
    row.direction = c.direction ?? 'signed'
    row.amount = c.direction ? minorToPad(c.value, decimals.value) : `${c.value < 0 ? '-' : ''}${minorToPad(c.value, decimals.value)}`
  }
  if (c.field === 'account') row.accountId = c.accountId
  return row
}

const name = ref('')
const enabled = ref(true)
const matchMode = ref<MatchMode>('all')
const rows = ref<Row[]>([])
const payeeId = ref('')
const categoryId = ref('')
const tagIds = ref<string[]>([])
const saving = ref(false)
const error = ref<string | null>(null)

watch(
  () => props.open,
  (open) => {
    if (!open) return
    const r = props.rule
    name.value = r?.name ?? ''
    enabled.value = r?.enabled ?? true
    matchMode.value = r?.matchMode ?? 'all'
    rows.value = r ? r.conditions.map(toRow) : [blankRow()]
    payeeId.value = ''
    categoryId.value = ''
    tagIds.value = []
    for (const a of r?.actions ?? []) {
      if (a.action === 'setPayee') payeeId.value = a.payeeId
      if (a.action === 'setCategory') categoryId.value = a.categoryId
      if (a.action === 'addTags') tagIds.value = [...a.tagIds]
    }
    error.value = null
    preview.value = null
  },
  { immediate: true },
)

/** Turn the rows into conditions; throws a readable error for a bad amount. */
function conditions(): RuleCondition[] {
  const out: RuleCondition[] = []
  for (const r of rows.value) {
    if (r.field === 'payee' || r.field === 'notes') out.push({ field: r.field, op: r.textOp, value: r.text })
    else if (r.field === 'account') out.push({ field: 'account', accountId: r.accountId })
    else {
      const parse = (text: string) => {
        const v = parseAmountInput(text, decimals.value)
        if (r.direction !== 'signed' && v < 0) throw new Error('enter the amount without a sign; choose money out or money in')
        return v
      }
      const direction = r.direction === 'signed' ? undefined : r.direction
      if (r.amountOp === 'between') {
        out.push({ field: 'amount', op: 'gte', value: parse(r.amount), direction })
        out.push({ field: 'amount', op: 'lte', value: parse(r.amountTo), direction })
      } else out.push({ field: 'amount', op: r.amountOp, value: parse(r.amount), direction })
    }
  }
  return out
}

function actions(): RuleAction[] {
  const out: RuleAction[] = []
  if (payeeId.value) out.push({ action: 'setPayee', payeeId: payeeId.value })
  if (categoryId.value) out.push({ action: 'setCategory', categoryId: categoryId.value })
  if (tagIds.value.length) out.push({ action: 'addTags', tagIds: tagIds.value })
  return out
}

function input(): RuleInput {
  return { name: name.value, enabled: enabled.value, matchMode: matchMode.value, conditions: conditions(), actions: actions() }
}

const hasBetween = computed(() => rows.value.some((r) => r.field === 'amount' && r.amountOp === 'between'))
const canSave = computed(() => !!name.value.trim() && rows.value.length > 0 && actions().length > 0 && !(hasBetween.value && matchMode.value === 'any'))

// --------------------------------------------------------------------- live preview
const preview = ref<RulePreview | null>(null)
const previewError = ref<string | null>(null)
const checking = ref(false)

const check = useDebounceFn(async () => {
  if (!props.open || !canSave.value) {
    preview.value = null
    return
  }
  checking.value = true
  try {
    preview.value = await api.rulePreview(props.rule?.id ?? null, input(), null, 'fillEmpty')
    previewError.value = null
  } catch (e) {
    preview.value = null
    previewError.value = errorMessage(e)
  } finally {
    checking.value = false
  }
}, 300)

watch([name, matchMode, rows, payeeId, categoryId, tagIds], () => void check(), { deep: true })

function toggleTag(id: string, on: boolean) {
  tagIds.value = on ? [...tagIds.value, id] : tagIds.value.filter((t) => t !== id)
}

async function save() {
  saving.value = true
  error.value = null
  try {
    const value = input()
    const saved = props.rule ? await api.ruleUpdate(props.rule.id, value) : await api.ruleCreate(value)
    emit('saved', saved)
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

const FIELDS: { id: Field; label: string }[] = [
  { id: 'payee', label: 'Payee' },
  { id: 'notes', label: 'Notes' },
  { id: 'amount', label: 'Amount' },
  { id: 'account', label: 'Account' },
]
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !saving && emit('update:open', o)">
    <DialogContent class="max-h-[90dvh] overflow-y-auto sm:max-w-xl">
      <DialogHeader>
        <DialogTitle>{{ rule ? 'Edit rule' : 'Add rule' }}</DialogTitle>
        <DialogDescription>
          Rules fill in new and imported transactions. They only fill a payee or category that is empty, and add tags.
        </DialogDescription>
      </DialogHeader>

      <form id="rule-form" class="space-y-5" novalidate @submit.prevent="save">
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end">
          <div class="space-y-2">
            <Label for="rule-name">Name</Label>
            <Input id="rule-name" v-model="name" maxlength="100" autocomplete="off" placeholder="Food delivery" required />
          </div>
          <div class="flex items-center gap-2 pb-2">
            <Switch id="rule-enabled" v-model="enabled" />
            <Label for="rule-enabled">On</Label>
          </div>
        </div>

        <fieldset class="space-y-3">
          <legend class="mb-2 flex flex-wrap items-center gap-2 text-sm font-medium">
            When
            <NativeSelect v-model="matchMode" aria-label="Match all or any condition" class="h-8 w-auto">
              <NativeSelectOption value="all">all of these match</NativeSelectOption>
              <NativeSelectOption value="any">any of these matches</NativeSelectOption>
            </NativeSelect>
          </legend>
          <div v-for="(r, i) in rows" :key="r.key" class="bg-muted/40 space-y-2 rounded-lg border p-3">
            <div class="flex flex-wrap items-center gap-2">
              <NativeSelect v-model="r.field" :aria-label="`Condition ${i + 1}: field`" class="h-9 w-auto">
                <NativeSelectOption v-for="f in FIELDS" :key="f.id" :value="f.id">{{ f.label }}</NativeSelectOption>
              </NativeSelect>
              <template v-if="r.field === 'payee' || r.field === 'notes'">
                <NativeSelect v-model="r.textOp" :aria-label="`Condition ${i + 1}: how to match`" class="h-9 w-auto">
                  <NativeSelectOption v-for="(label, op) in TEXT_OP_LABEL" :key="op" :value="op">{{ label }}</NativeSelectOption>
                </NativeSelect>
              </template>
              <template v-else-if="r.field === 'amount'">
                <NativeSelect v-model="r.direction" :aria-label="`Condition ${i + 1}: money out or in`" class="h-9 w-auto">
                  <NativeSelectOption value="expense">Money out</NativeSelectOption>
                  <NativeSelectOption value="income">Money in</NativeSelectOption>
                  <NativeSelectOption value="signed">Signed amount</NativeSelectOption>
                </NativeSelect>
                <NativeSelect v-model="r.amountOp" :aria-label="`Condition ${i + 1}: comparison`" class="h-9 w-auto">
                  <NativeSelectOption v-for="(label, op) in AMOUNT_OP_LABEL" :key="op" :value="op">{{ label }}</NativeSelectOption>
                  <NativeSelectOption value="between">is between</NativeSelectOption>
                </NativeSelect>
              </template>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                class="ml-auto"
                :disabled="rows.length === 1"
                :aria-label="`Remove condition ${i + 1}`"
                @click="rows = rows.filter((x) => x.key !== r.key)"
              >
                <Trash2Icon aria-hidden="true" />
              </Button>
            </div>
            <Input
              v-if="r.field === 'payee' || r.field === 'notes'"
              v-model="r.text"
              maxlength="200"
              autocomplete="off"
              :aria-label="`Condition ${i + 1}: text`"
              :placeholder="r.field === 'payee' ? 'swiggy' : 'NEFT'"
            />
            <div v-else-if="r.field === 'amount'" class="flex items-center gap-2">
              <Input v-model="r.amount" inputmode="decimal" autocomplete="off" :aria-label="`Condition ${i + 1}: amount`" placeholder="500" />
              <template v-if="r.amountOp === 'between'">
                <span class="text-muted-foreground text-sm">and</span>
                <Input v-model="r.amountTo" inputmode="decimal" autocomplete="off" :aria-label="`Condition ${i + 1}: up to amount`" placeholder="1000" />
              </template>
            </div>
            <NativeSelect v-else v-model="r.accountId" :aria-label="`Condition ${i + 1}: account`" class="w-full">
              <NativeSelectOption v-for="a in ledger.openAccounts" :key="a.id" :value="a.id">{{ a.name }}</NativeSelectOption>
            </NativeSelect>
            <p v-if="r.field === 'payee'" class="text-muted-foreground text-xs">Matches the payee's name and, on import, the bank's own text. Case and extra spaces are ignored.</p>
          </div>
          <p v-if="hasBetween && matchMode === 'any'" class="text-destructive text-sm" role="alert">
            “Is between” needs “all of these match”.
          </p>
          <Button type="button" variant="outline" size="sm" :disabled="rows.length >= 20" @click="rows = [...rows, blankRow()]">
            <PlusIcon aria-hidden="true" /> Add condition
          </Button>
        </fieldset>

        <fieldset class="space-y-3">
          <legend class="mb-2 text-sm font-medium">Then set</legend>
          <div class="space-y-2">
            <Label for="rule-payee">Payee</Label>
            <NativeSelect id="rule-payee" v-model="payeeId" class="w-full">
              <NativeSelectOption value="">Leave as it is</NativeSelectOption>
              <NativeSelectOption v-for="p in ledger.payees" :key="p.id" :value="p.id">{{ p.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="space-y-2">
            <Label for="rule-category">Category</Label>
            <CategorySelect id="rule-category" v-model="categoryId" none-label="Leave as it is" />
          </div>
          <div v-if="ledger.tags.length" class="space-y-2">
            <p id="rule-tags" class="text-sm font-medium">Add tags</p>
            <div class="flex flex-wrap gap-3" role="group" aria-labelledby="rule-tags">
              <label v-for="t in ledger.tags" :key="t.id" class="flex items-center gap-2 text-sm">
                <Checkbox :model-value="tagIds.includes(t.id)" @update:model-value="(v) => toggleTag(t.id, v === true)" />
                {{ t.name }}
              </label>
            </div>
          </div>
          <p v-if="!actions().length" class="text-muted-foreground text-sm">Choose at least one thing to set.</p>
        </fieldset>

        <div class="min-h-10 rounded-lg border p-3 text-sm" role="status" aria-live="polite">
          <span v-if="checking" class="text-muted-foreground flex items-center gap-2"><Spinner class="size-4" /> Checking past transactions…</span>
          <template v-else-if="preview">
            <p>
              Matches <strong>{{ preview.matched }}</strong> past transaction{{ preview.matched === 1 ? '' : 's' }}<template v-if="preview.matched">; it would fill in <strong>{{ preview.changed }}</strong></template>.
            </p>
            <p v-if="preview.matched && preview.shadowed === preview.matched" class="mt-2 flex gap-2 text-amber-700 dark:text-amber-400">
              <AlertTriangleIcon class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              An earlier rule already sets this for every match, so this rule would never change a new transaction. Move it up the list, or make the earlier rule narrower.
            </p>
            <p v-else-if="preview.shadowed" class="text-muted-foreground mt-2">
              For {{ preview.shadowed }} of them an earlier rule sets this first.
            </p>
          </template>
          <span v-else-if="previewError" class="text-destructive">{{ previewError }}</span>
          <span v-else class="text-muted-foreground">Fill in a condition and an action to see how many past transactions match.</span>
        </div>

        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </form>
      <DialogFooter>
        <Button variant="ghost" :disabled="saving" @click="emit('update:open', false)">Cancel</Button>
        <Button type="submit" form="rule-form" :disabled="saving || !canSave">
          <Spinner v-if="saving" class="size-4" />
          Save
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
