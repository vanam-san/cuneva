<script setup lang="ts">
import { ArrowRightIcon, ShieldCheckIcon } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Spinner } from '@/components/ui/spinner'
import { addDaysIso } from '@/lib/recurrence'
import { dayLabel, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type Rule, type RuleMode, type RulePreview } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

/**
 * Apply one rule to past transactions: pick a start date and whether to fill only empty fields
 * (the default) or overwrite. Shows what would change, the months affected and what is left
 * alone, then applies it after a safety backup (made by Rust), so it can be undone by restoring.
 */
const props = defineProps<{ open: boolean; rule: Rule | null }>()
const emit = defineEmits<{ 'update:open': [value: boolean]; applied: [] }>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const settings = useSettingsStore()
const today = todayIso()

const fromDate = ref(addDaysIso(today, -90) ?? today)
const allTime = ref(false)
const mode = ref<RuleMode>('fillEmpty')
const preview = ref<RulePreview | null>(null)
const loading = ref(false)
const applying = ref(false)
const error = ref<string | null>(null)

const monthRange = computed(() => {
  const m = preview.value?.months ?? []
  if (!m.length) return ''
  return m.length === 1 ? ` (${m[0]})` : ` (${m[0]} to ${m[m.length - 1]})`
})

const from = computed(() => (allTime.value ? null : fromDate.value || null))

async function load() {
  if (!props.open || !props.rule) return
  loading.value = true
  error.value = null
  try {
    const r = props.rule
    preview.value = await api.rulePreview(r.id, { name: r.name, enabled: true, matchMode: r.matchMode, conditions: r.conditions, actions: r.actions }, from.value, mode.value)
  } catch (e) {
    preview.value = null
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

watch(
  () => props.open,
  (open) => {
    if (!open) return
    fromDate.value = addDaysIso(today, -90) ?? today
    allTime.value = false
    mode.value = 'fillEmpty'
    void load()
  },
  { immediate: true },
)
watch([from, mode], () => void load())

function money(minor: number, accountId: string) {
  const c = ledger.accountCurrency(accountId)
  return formatMoney(minor, c, ledger.decimals(c))
}

const category = (id: string | null) => (id ? (ledger.categoryById.get(id)?.name ?? '—') : 'No category')
const payee = (id: string | null) => (id ? (ledger.payeeById.get(id)?.name ?? '—') : 'No payee')

async function apply() {
  if (!props.rule) return
  applying.value = true
  error.value = null
  try {
    const result = await api.ruleApply(props.rule.id, from.value, mode.value)
    await ledger.changed()
    toast.success(`${result.changed} transaction${result.changed === 1 ? '' : 's'} updated`, {
      description: result.safetyBackup ? 'A safety backup was made first. To undo, restore it from Backup.' : undefined,
      duration: 10_000,
    })
    emit('applied')
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    applying.value = false
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !applying && emit('update:open', o)">
    <DialogContent class="max-h-[90dvh] overflow-y-auto sm:max-w-lg">
      <DialogHeader>
        <DialogTitle>Apply “{{ rule?.name }}” to past transactions</DialogTitle>
        <DialogDescription>Reconciled transactions, transfers and splits are never changed.</DialogDescription>
      </DialogHeader>

      <div class="space-y-4">
        <div class="space-y-2">
          <Label for="apply-from">From</Label>
          <div class="flex flex-wrap items-center gap-3">
            <Input id="apply-from" v-model="fromDate" type="date" class="w-auto" :disabled="allTime" :max="today" />
            <label class="flex items-center gap-2 text-sm">
              <Checkbox v-model="allTime" />
              All time
            </label>
          </div>
        </div>
        <RadioGroup v-model="mode" aria-label="What to change" class="gap-3">
          <label class="flex items-start gap-3 text-sm">
            <RadioGroupItem value="fillEmpty" class="mt-0.5" />
            <span><span class="font-medium">Fill empty fields only</span><br /><span class="text-muted-foreground">Keeps every payee and category already set.</span></span>
          </label>
          <label class="flex items-start gap-3 text-sm">
            <RadioGroupItem value="overwrite" class="mt-0.5" />
            <span><span class="font-medium">Overwrite</span><br /><span class="text-muted-foreground">Replaces the payee and category the rule sets, also where you chose one.</span></span>
          </label>
        </RadioGroup>

        <div class="rounded-lg border p-3 text-sm" role="status" aria-live="polite">
          <span v-if="loading" class="text-muted-foreground flex items-center gap-2"><Spinner class="size-4" /> Checking…</span>
          <template v-else-if="preview">
            <p v-if="!preview.changed">Nothing to change: {{ preview.matched }} transaction{{ preview.matched === 1 ? '' : 's' }} match and already have what this rule sets.</p>
            <template v-else>
              <p>
                <strong>{{ preview.changed }}</strong> transaction{{ preview.changed === 1 ? '' : 's' }} will change, in
                <strong>{{ preview.months.length }}</strong> budget month{{ preview.months.length === 1 ? '' : 's' }}{{ monthRange }}.
              </p>
              <p v-if="preview.months.length > 1" class="text-muted-foreground mt-1">Budgets for those months will show the new categories.</p>
            </template>
            <p v-if="preview.skippedReconciled || preview.skippedOther" class="text-muted-foreground mt-1">
              Left alone: {{ preview.skippedReconciled }} reconciled, {{ preview.skippedOther }} transfers or splits.
            </p>
          </template>
        </div>

        <ul v-if="preview?.changes.length" class="max-h-64 divide-y overflow-y-auto rounded-lg border" aria-label="Changes">
          <li v-for="c in preview.changes.slice(0, 50)" :key="c.transactionId" class="space-y-0.5 px-3 py-2 text-sm">
            <div class="flex justify-between gap-2">
              <span class="truncate">{{ dayLabel(c.date, today, settings.locale) }} · {{ payee(c.payeeId) }}</span>
              <span class="tabular-nums">{{ money(c.amount, c.accountId) }}</span>
            </div>
            <p v-if="c.newCategoryId" class="text-muted-foreground flex items-center gap-1 text-xs">
              {{ category(c.categoryId) }} <ArrowRightIcon class="size-3" aria-label="becomes" /> {{ category(c.newCategoryId) }}
            </p>
            <p v-if="c.newPayeeId" class="text-muted-foreground flex items-center gap-1 text-xs">
              {{ payee(c.payeeId) }} <ArrowRightIcon class="size-3" aria-label="becomes" /> {{ payee(c.newPayeeId) }}
            </p>
            <p v-if="c.addedTagIds.length" class="text-muted-foreground text-xs">
              + {{ c.addedTagIds.map((t) => ledger.tagById.get(t)?.name ?? '—').join(', ') }}
            </p>
          </li>
        </ul>
        <p v-if="(preview?.changed ?? 0) > 50" class="text-muted-foreground text-xs">Showing the first 50.</p>

        <p v-if="preview?.changed && api.kind === 'tauri'" class="text-muted-foreground flex gap-2 text-xs">
          <ShieldCheckIcon class="size-4 shrink-0" aria-hidden="true" />
          A safety backup is made first, so this can be undone by restoring it from Backup.
        </p>
        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </div>

      <DialogFooter>
        <Button variant="ghost" :disabled="applying" @click="emit('update:open', false)">Cancel</Button>
        <Button :disabled="applying || loading || !preview?.changed" @click="apply">
          <Spinner v-if="applying" class="size-4" />
          Apply to {{ preview?.changed ?? 0 }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
