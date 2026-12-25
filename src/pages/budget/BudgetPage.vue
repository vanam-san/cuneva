<script setup lang="ts">
import { ChevronLeftIcon, ChevronRightIcon, CircleAlertIcon, CopyIcon, InfoIcon, PiggyBankIcon, TriangleAlertIcon } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { toast } from 'vue-sonner'
import MonthlyBudgetCard from '@/components/budget/MonthlyBudgetCard.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import { nextMonth, previousMonth, spentShare } from '@/lib/budget'
import { minorToPad, parseAmountInput, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type BudgetLine, type BudgetView } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

/**
 * The envelope budget (PROJECT_SHEET §4, D3, D22): for a month, what is assigned to each
 * expense category, what was spent (activity) and what is left (available), and "To budget",
 * the money that still has no job. All in the base currency.
 */
const api = ledgerBackend()
const ledger = useLedgerStore()
const preview = api.kind === 'preview'

const month = ref(todayIso().slice(0, 7))
const view = ref<BudgetView | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)
const showHidden = ref(false)
const editing = ref<string | null>(null)
const draft = ref('')
const draftError = ref<string | null>(null)
const saving = ref(false)

let ticket = 0
async function load() {
  const mine = ++ticket
  loading.value = !view.value || view.value.month !== month.value
  error.value = null
  try {
    await ledger.load()
    const v = await api.budgetView(month.value)
    if (mine === ticket) view.value = v
  } catch (e) {
    if (mine === ticket) error.value = errorMessage(e)
  } finally {
    if (mine === ticket) loading.value = false
  }
}

onMounted(load)
watch(month, () => {
  editing.value = null
  void load()
})
watch(() => ledger.revision, () => void load())

const monthLabel = computed(() => new Intl.DateTimeFormat('en-IN', { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(`${month.value}-01T00:00:00Z`)))
const isThisMonth = computed(() => month.value === todayIso().slice(0, 7))
const currency = computed(() => view.value?.currency ?? ledger.baseCurrency)
const decimals = computed(() => view.value?.decimals ?? 2)
const money = (minor: number, sign?: 'exceptZero') => formatMoney(minor, currency.value, decimals.value, sign ? { sign } : {})

const lineById = computed(() => new Map((view.value?.lines ?? []).map((l) => [l.categoryId, l])))
const groups = computed(() =>
  ledger.groups
    .filter((g) => g.kind === 'expense')
    .map((g) => ({
      ...g,
      rows: g.categories
        .filter((c) => showHidden.value || (!c.hidden && !g.hidden) || hasAmounts(lineById.value.get(c.id)))
        .map((c) => ({ category: c, line: lineById.value.get(c.id) }))
        .filter((r): r is { category: typeof r.category; line: BudgetLine } => !!r.line),
    }))
    .filter((g) => g.rows.length),
)
const hiddenCount = computed(
  () =>
    ledger.groups
      .filter((g) => g.kind === 'expense')
      .flatMap((g) => g.categories.filter((c) => c.hidden || g.hidden))
      .filter((c) => !hasAmounts(lineById.value.get(c.id))).length,
)

function hasAmounts(line?: BudgetLine) {
  return !!line && (line.assigned !== 0 || line.activity !== 0 || line.available !== 0)
}

function groupTotal(rows: { line: BudgetLine }[], key: 'assigned' | 'activity' | 'available') {
  return rows.reduce((sum, r) => sum + r.line[key], 0)
}

function startEdit(line: BudgetLine) {
  if (editing.value === line.categoryId) {
    editing.value = null
    return
  }
  editing.value = line.categoryId
  draft.value = minorToPad(line.assigned, decimals.value)
  draftError.value = null
}

async function saveAssigned(line: BudgetLine) {
  draftError.value = null
  let assigned: number
  try {
    assigned = draft.value.trim() ? parseAmountInput(draft.value, decimals.value) : 0
  } catch (e) {
    draftError.value = errorMessage(e)
    return
  }
  saving.value = true
  try {
    await api.budgetSet({ month: month.value, categoryId: line.categoryId, assigned, rollover: line.rollover })
    editing.value = null
    await load()
  } catch (e) {
    draftError.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

async function setRollover(line: BudgetLine, on: boolean) {
  try {
    await api.budgetSet({ month: month.value, categoryId: line.categoryId, assigned: line.assigned, rollover: on })
    await load()
  } catch (e) {
    toast.error('Could not change rollover', { description: errorMessage(e) })
  }
}

async function copyLastMonth() {
  try {
    const n = await api.budgetCopyLastMonth(month.value)
    toast.success(n ? `Copied ${n} amount${n === 1 ? '' : 's'} from last month` : 'Nothing to copy', {
      description: n ? 'Categories that already had an amount this month were left as they were.' : 'Last month had no assigned amounts, or every category here already has one.',
    })
    await load()
  } catch (e) {
    toast.error('Could not copy last month', { description: errorMessage(e) })
  }
}

function share(line: BudgetLine) {
  const s = spentShare(line)
  return s === null ? null : Math.min(100, Math.round(s * 100))
}

const totals = computed(() => [
  { label: 'Income', value: view.value?.income ?? 0 },
  { label: 'Assigned', value: view.value?.assigned ?? 0 },
  { label: 'Available', value: view.value?.available ?? 0 },
])

const incomeName = (id: string | null) => (id ? (ledger.categoryById.get(id)?.name ?? 'Deleted category') : 'Starting balances')
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Budget" description="Give every rupee a job: assign money to categories, then spend from them." :icon="PiggyBankIcon" />

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-1" role="group" aria-label="Month">
        <Button variant="ghost" size="icon" aria-label="Previous month" @click="month = previousMonth(month)"><ChevronLeftIcon aria-hidden="true" /></Button>
        <h2 class="min-w-36 text-center text-lg font-semibold" aria-live="polite">{{ monthLabel }}</h2>
        <Button variant="ghost" size="icon" aria-label="Next month" @click="month = nextMonth(month)"><ChevronRightIcon aria-hidden="true" /></Button>
        <Button v-if="!isThisMonth" variant="link" size="sm" @click="month = todayIso().slice(0, 7)">This month</Button>
      </div>
      <Button variant="outline" size="sm" :disabled="loading" @click="copyLastMonth"><CopyIcon aria-hidden="true" /> Copy last month</Button>
    </div>

    <Alert v-if="error" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>The budget could not be loaded</AlertTitle>
      <AlertDescription class="flex flex-wrap items-center gap-2">{{ error }} <Button size="sm" variant="outline" @click="load">Try again</Button></AlertDescription>
    </Alert>

    <template v-else>
      <Card>
        <CardContent class="flex flex-col gap-4 p-4 sm:flex-row sm:flex-wrap sm:p-5">
          <div class="sm:flex-1">
            <p class="text-muted-foreground text-sm">To budget</p>
            <Skeleton v-if="loading" class="mt-1 h-8 w-32" />
            <p v-else class="text-2xl font-semibold whitespace-nowrap tabular-nums" :class="view && view.toBudget < 0 ? 'text-destructive' : ''">{{ money(view?.toBudget ?? 0) }}</p>
            <p v-if="view && view.toBudget < 0 && !loading" class="text-destructive text-xs">More is assigned than came in. Lower an amount or add income.</p>
          </div>
          <div v-for="item in totals" :key="item.label" class="sm:flex-1">
            <p class="text-muted-foreground text-sm">{{ item.label }}</p>
            <Skeleton v-if="loading" class="mt-1 h-6 w-24" />
            <p v-else class="text-lg font-medium whitespace-nowrap tabular-nums">{{ money(item.value) }}</p>
          </div>
          <p v-if="view && !loading" class="text-muted-foreground text-xs sm:basis-full">
            Carried in from last month: {{ money(view.carriedToBudget, 'exceptZero') }}. Spent this month: {{ money(-view.activity) }}.
          </p>
        </CardContent>
      </Card>

      <MonthlyBudgetCard :month="month" :month-label="monthLabel" :monthly="view?.monthly ?? null" :currency="currency" :decimals="decimals" :loading="loading" @changed="load" />
      <Alert v-if="view?.overspent" variant="destructive">
        <TriangleAlertIcon aria-hidden="true" />
        <AlertTitle>{{ view.overspent }} categor{{ view.overspent === 1 ? 'y is' : 'ies are' }} overspent</AlertTitle>
        <AlertDescription>Move money in from another category, or leave it: with rollover off, the overspending is taken from next month's To budget.</AlertDescription>
      </Alert>
      <Alert v-if="view?.missingRates">
        <TriangleAlertIcon aria-hidden="true" />
        <AlertTitle>{{ view.missingRates }} amount{{ view.missingRates === 1 ? ' has' : 's have' }} no exchange rate</AlertTitle>
        <AlertDescription class="flex flex-wrap items-center gap-2">
          {{ view.missingCurrencies.join(', ') }} amounts with no rate on or before their date are left out.
          <RouterLink to="/settings/currency" class="underline underline-offset-4">Add a rate</RouterLink>
        </AlertDescription>
      </Alert>
      <Alert v-if="view?.uncategorizedCount">
        <InfoIcon aria-hidden="true" />
        <AlertDescription>
          {{ view.uncategorizedCount }} transaction{{ view.uncategorizedCount === 1 ? '' : 's' }} this month {{ view.uncategorizedCount === 1 ? 'has' : 'have' }} no category
          ({{ money(view.uncategorizedAmount) }}) and {{ view.uncategorizedCount === 1 ? 'counts' : 'count' }} nowhere in the budget.
          <RouterLink to="/transactions" class="underline underline-offset-4">Open transactions</RouterLink>
        </AlertDescription>
      </Alert>

      <div v-if="loading" class="space-y-3" role="status" aria-label="Loading the budget">
        <Skeleton v-for="i in 4" :key="i" class="h-16 w-full" />
      </div>
      <Card v-else-if="!groups.length">
        <CardContent class="text-muted-foreground p-6 text-center text-sm">
          No expense categories to budget. <RouterLink to="/categories" class="underline underline-offset-4">Add categories</RouterLink>
        </CardContent>
      </Card>
      <template v-else>
        <Card v-for="g in groups" :key="g.id" class="gap-0 py-0">
          <CardHeader class="flex flex-row items-center justify-between gap-2 border-b px-4 py-3">
            <CardTitle class="text-sm">{{ g.name }}</CardTitle>
            <p class="text-muted-foreground text-xs tabular-nums">
              <span class="hidden sm:inline">Assigned {{ money(groupTotal(g.rows, 'assigned')) }} · </span>Available {{ money(groupTotal(g.rows, 'available')) }}
            </p>
          </CardHeader>
          <ul class="divide-y">
            <li v-for="{ category, line } in g.rows" :key="category.id">
              <button
                type="button"
                class="hover:bg-muted/50 grid w-full grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1 px-4 py-3 text-left sm:grid-cols-[1fr_8rem_8rem_8rem]"
                :aria-expanded="editing === category.id"
                :aria-controls="`budget-${category.id}`"
                @click="startEdit(line)"
              >
                <span class="min-w-0">
                  <span class="block truncate font-medium">{{ category.name }}<span v-if="category.hidden" class="text-muted-foreground text-xs"> (hidden)</span></span>
                  <Progress
                    v-if="share(line) !== null"
                    :model-value="share(line)!"
                    class="mt-1 h-1.5"
                    :class="share(line)! >= 100 ? '[&>*]:bg-destructive' : share(line)! >= 80 ? '[&>*]:bg-amber-500' : ''"
                    :aria-label="`${share(line)}% of ${category.name} spent`"
                  />
                </span>
                <span class="hidden text-right text-sm tabular-nums sm:block">{{ money(line.assigned) }}</span>
                <span class="hidden text-right text-sm tabular-nums sm:block">{{ money(line.activity) }}</span>
                <span
                  class="justify-self-end rounded-full px-2 py-0.5 text-right text-sm font-medium tabular-nums"
                  :class="line.available < 0 && line.budgeted ? 'bg-destructive/15 text-destructive' : line.available > 0 ? 'bg-success/15 text-success' : 'text-muted-foreground'"
                >
                  {{ money(line.available) }}
                </span>
              </button>
              <div v-if="editing === category.id" :id="`budget-${category.id}`" class="bg-muted/30 space-y-3 px-4 pt-1 pb-4">
                <dl class="grid grid-cols-3 gap-2 text-sm">
                  <div><dt class="text-muted-foreground text-xs">Carried in</dt><dd class="tabular-nums">{{ money(line.carried) }}</dd></div>
                  <div><dt class="text-muted-foreground text-xs">Spent</dt><dd class="tabular-nums">{{ money(line.activity) }}</dd></div>
                  <div><dt class="text-muted-foreground text-xs">Available</dt><dd class="tabular-nums">{{ money(line.available) }}</dd></div>
                </dl>
                <form class="flex flex-wrap items-end gap-2" @submit.prevent="saveAssigned(line)">
                  <div class="min-w-0 flex-1 space-y-1">
                    <Label :for="`assign-${category.id}`">Assigned in {{ monthLabel }} ({{ currency }})</Label>
                    <Input :id="`assign-${category.id}`" v-model="draft" inputmode="decimal" autocomplete="off" class="tabular-nums" />
                  </div>
                  <Button type="submit" :disabled="saving">Save</Button>
                  <Button type="button" variant="ghost" @click="editing = null">Cancel</Button>
                </form>
                <p v-if="draftError" class="text-destructive text-sm" role="alert">{{ draftError }}</p>
                <div class="flex items-center justify-between gap-4">
                  <div>
                    <Label :for="`rollover-${category.id}`">Roll over</Label>
                    <p class="text-muted-foreground text-xs">
                      On: what is left (or overspent) stays with {{ category.name }} next month. Off: it goes back to To budget. Applies from {{ monthLabel }} on.
                    </p>
                  </div>
                  <Switch :id="`rollover-${category.id}`" :model-value="line.rollover" @update:model-value="(v) => setRollover(line, v)" />
                </div>
              </div>
            </li>
          </ul>
        </Card>
        <div class="flex flex-wrap items-center gap-2">
          <Switch id="budget-hidden" v-model="showHidden" />
          <Label for="budget-hidden">Show hidden categories<span v-if="hiddenCount" class="text-muted-foreground"> ({{ hiddenCount }})</span></Label>
        </div>
      </template>

      <Card v-if="view && !loading">
        <CardHeader>
          <CardTitle class="text-base">Income in {{ monthLabel }}</CardTitle>
          <CardDescription>Income categories and the starting balances of budget accounts are money to budget.</CardDescription>
        </CardHeader>
        <CardContent>
          <p v-if="!view.incomeLines.length" class="text-muted-foreground text-sm">No income this month yet.</p>
          <ul v-else class="divide-y text-sm">
            <li v-for="l in view.incomeLines" :key="l.categoryId ?? 'opening'" class="flex justify-between gap-2 py-2">
              <span>{{ incomeName(l.categoryId) }}</span><span class="tabular-nums">{{ money(l.amount) }}</span>
            </li>
          </ul>
        </CardContent>
      </Card>
    </template>
  </div>
</template>
