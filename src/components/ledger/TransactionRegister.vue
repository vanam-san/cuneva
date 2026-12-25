<script setup lang="ts">
import {
  CheckSquareIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  CircleAlertIcon,
  DownloadIcon,
  FilterIcon,
  PencilIcon,
  PlusIcon,
  ReceiptTextIcon,
  Trash2Icon,
  XIcon,
} from '@lucide/vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { refDebounced, useMediaQuery, useResizeObserver } from '@vueuse/core'
import { computed, nextTick, onMounted, reactive, ref, shallowRef, watch } from 'vue'
import { toast } from 'vue-sonner'
import BulkEditDialog from '@/components/ledger/BulkEditDialog.vue'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import TransactionEditor from '@/components/ledger/TransactionEditor.vue'
import TransactionRow from '@/components/ledger/TransactionRow.vue'
import SearchInput from '@/components/forms/SearchInput.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { isTauri } from '@/composables/usePlatform'
import {
  dayLabel,
  groupByDay,
  parseAmountInput,
  periodLabel,
  periodOf,
  shiftPeriod,
  todayIso,
  VIEW_LABEL,
  type RegisterItem,
  type RegisterView,
} from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type ClearedState, type Transaction, type TransactionFilter, type TransactionSummary } from '@/services/ledger'
import { CLEARED_LABEL, EXPORT_LABEL, exportTransactions, type ExportFormat } from '@/services/statements'
import { formatMoney, useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

/**
 * The transaction register: newest first, read 200 rows at a time with a keyset cursor and
 * drawn as a virtual list (two columns on tablets), so 10,000+ transactions stay smooth.
 */
const props = defineProps<{
  /** Show one account only (account detail page). */
  accountId?: string | null
}>()

const PAGE = 200
const api = ledgerBackend()
const ledger = useLedgerStore()
const settings = useSettingsStore()
const confirm = useConfirm()
const today = todayIso()

// ------------------------------------------------------------------------------ filters
const view = ref<RegisterView>('all')
const anchor = ref(today)
const search = ref('')
const searchDebounced = refDebounced(search, 150)
const filters = reactive({
  accountId: '',
  categoryId: '',
  payeeId: '',
  tagId: '',
  cleared: '' as ClearedState | '',
  fromDate: '',
  toDate: '',
  minAmount: '',
  maxAmount: '',
})
const filtersOpen = ref(false)

const accountFixed = computed(() => !!props.accountId)
const filterCurrency = computed(() => {
  const id = props.accountId || filters.accountId
  return id ? ledger.accountCurrency(id) : ledger.baseCurrency
})

/** The amount limits as minor units, or the reason one cannot be read. */
const amountLimits = computed(() => {
  const d = ledger.decimals(filterCurrency.value)
  const read = (text: string) => (text.trim() ? parseAmountInput(text, d) : undefined)
  try {
    return { min: read(filters.minAmount), max: read(filters.maxAmount), error: null }
  } catch (e) {
    return { min: undefined, max: undefined, error: errorMessage(e) }
  }
})
const filterError = computed(() => amountLimits.value.error)

const filter = computed<TransactionFilter>(() => {
  const f: TransactionFilter = {}
  const account = props.accountId || filters.accountId
  if (account) f.accountId = account
  if (filters.categoryId) f.categoryId = filters.categoryId
  if (filters.payeeId) f.payeeId = filters.payeeId
  if (filters.tagId) f.tagId = filters.tagId
  if (filters.cleared) f.cleared = filters.cleared
  if (searchDebounced.value.trim()) f.search = searchDebounced.value.trim()
  if (view.value === 'all') {
    if (filters.fromDate) f.fromDate = filters.fromDate
    if (filters.toDate) f.toDate = filters.toDate
  } else {
    const p = periodOf(view.value, anchor.value)
    f.fromDate = p.from
    f.toDate = p.to
  }
  if (amountLimits.value.min !== undefined) f.minAmount = amountLimits.value.min
  if (amountLimits.value.max !== undefined) f.maxAmount = amountLimits.value.max
  return f
})

const activeFilters = computed(
  () =>
    [filters.accountId && !accountFixed.value, filters.categoryId, filters.payeeId, filters.tagId, filters.cleared, filters.minAmount, filters.maxAmount]
      .filter(Boolean).length + (view.value === 'all' && (filters.fromDate || filters.toDate) ? 1 : 0),
)

function clearFilters() {
  Object.assign(filters, { accountId: '', categoryId: '', payeeId: '', tagId: '', cleared: '', fromDate: '', toDate: '', minAmount: '', maxAmount: '' })
  search.value = ''
}

function setView(v: RegisterView) {
  view.value = v
  anchor.value = today
}

// --------------------------------------------------------------------------------- data
// Rows are replaced, never changed in place: no deep reactivity for hundreds of objects.
const rows = shallowRef<Transaction[]>([])
const summary = shallowRef<TransactionSummary[]>([])
const loading = ref(true)
/** The spinner shows only until the first page arrives; later refreshes keep the current rows on screen. */
const loaded = ref(false)
const firstLoad = computed(() => loading.value && !loaded.value)
const loadingMore = ref(false)
const done = ref(false)
const error = ref<string | null>(null)
let ticket = 0

async function reload() {
  const mine = ++ticket
  loading.value = true
  error.value = null
  done.value = false
  try {
    const f = filter.value
    const [page, totals] = await Promise.all([api.transactionList({ ...f, limit: PAGE }), api.transactionSummary(f)])
    if (mine !== ticket) return
    rows.value = page
    summary.value = totals
    done.value = page.length < PAGE
    loaded.value = true
    pruneSelection()
  } catch (e) {
    if (mine === ticket) error.value = errorMessage(e)
  } finally {
    if (mine === ticket) loading.value = false
  }
}

async function loadMore() {
  if (done.value || loading.value || loadingMore.value || !rows.value.length) return
  const mine = ticket
  const last = rows.value[rows.value.length - 1]!
  loadingMore.value = true
  try {
    const page = await api.transactionList({ ...filter.value, limit: PAGE, before: { date: last.date, id: last.id } })
    if (mine !== ticket) return
    rows.value = [...rows.value, ...page]
    done.value = page.length < PAGE
  } catch (e) {
    if (mine === ticket) toast.error('More transactions could not be loaded', { description: errorMessage(e) })
  } finally {
    loadingMore.value = false
  }
}

watch([filter, () => ledger.revision], () => void reload(), { deep: true })
onMounted(async () => {
  await ledger.load()
  await reload()
})

// --------------------------------------------------------------------------- virtual list
const twoColumns = useMediaQuery('(min-width: 768px)')
type Line = { kind: 'day'; key: string; date: string; count: number } | { kind: 'cards'; key: string; txs: Transaction[] }

const lines = computed<Line[]>(() => {
  const out: Line[] = []
  const per = twoColumns.value ? 2 : 1
  let pending: Transaction[] = []
  const flush = () => {
    if (pending.length) out.push({ kind: 'cards', key: pending.map((t) => t.id).join('|'), txs: pending })
    pending = []
  }
  for (const item of groupByDay(rows.value) as RegisterItem[]) {
    if (item.kind === 'day') {
      flush()
      out.push(item)
    } else {
      pending.push(item.tx)
      if (pending.length === per) flush()
    }
  }
  flush()
  return out
})

const listEl = ref<HTMLElement | null>(null)
const scrollEl = ref<HTMLElement | null>(null)
const scrollMargin = ref(0)

function measureMargin() {
  const list = listEl.value
  const scroller = scrollEl.value
  if (!list || !scroller) return
  scrollMargin.value = list.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop
}

onMounted(() => {
  scrollEl.value = document.getElementById('main-content')
  void nextTick(measureMargin)
})
useResizeObserver(scrollEl, measureMargin)
// The list is rendered only once there are rows to show (v-if, not v-show): a row measured
// inside a hidden list reads 0 px, the virtualizer caches that and skips ahead, and the
// register then opened on its oldest rows. Measure the offset again whenever the list mounts.
watch(listEl, measureMargin, { flush: 'post' })

const virtualizer = useVirtualizer(
  computed(() => ({
    count: lines.value.length,
    getScrollElement: () => scrollEl.value,
    estimateSize: (i: number) => (lines.value[i]?.kind === 'day' ? 40 : 76),
    getItemKey: (i: number) => lines.value[i]?.key ?? i,
    overscan: 10,
    scrollMargin: scrollMargin.value,
  })),
)
const virtualRows = computed(() => virtualizer.value.getVirtualItems())
const totalSize = computed(() => virtualizer.value.getTotalSize())

watch(virtualRows, (items) => {
  const last = items[items.length - 1]
  if (last && last.index >= lines.value.length - 15) void loadMore()
})

function measure(el: unknown) {
  if (el instanceof Element) virtualizer.value.measureElement(el)
}

// ------------------------------------------------------------------------------- summary
const totalCount = computed(() => summary.value.reduce((n, s) => n + s.count, 0))
const money = (minor: number, code: string) => formatMoney(minor, code, ledger.decimals(code))

// ----------------------------------------------------------------------------- selection
const selecting = ref(false)
const selected = ref(new Set<string>())

function toggle(tx: Transaction) {
  const next = new Set(selected.value)
  if (next.has(tx.id)) next.delete(tx.id)
  else next.add(tx.id)
  selected.value = next
}

function pruneSelection() {
  if (!selected.value.size) return
  const present = new Set(rows.value.map((r) => r.id))
  selected.value = new Set([...selected.value].filter((id) => present.has(id)))
}

function stopSelecting() {
  selecting.value = false
  selected.value = new Set()
}

function selectAllLoaded() {
  selected.value = new Set(rows.value.slice(0, 5000).map((r) => r.id))
}

const bulkOpen = ref(false)
const deleting = ref(false)

async function bulkDelete() {
  const ids = [...selected.value]
  const ok = await confirm({
    title: `Delete ${ids.length} transaction${ids.length === 1 ? '' : 's'}?`,
    description: 'Transfers are deleted with both sides and splits with all their parts. This cannot be undone.',
    confirmLabel: 'Delete',
    destructive: true,
  })
  if (!ok) return
  deleting.value = true
  try {
    const result = await api.transactionBulkDelete(ids)
    toast.success(`${result.changed} deleted`)
    stopSelecting()
    await ledger.changed()
  } catch (e) {
    toast.error('Nothing was deleted', { description: errorMessage(e) })
  } finally {
    deleting.value = false
  }
}

// ------------------------------------------------------------------------- edit and add
const editorOpen = ref(false)
const editing = ref<Transaction | null>(null)
const quick = ref(false)

function openEditor(tx: Transaction | null, quickAdd = false) {
  editing.value = tx
  quick.value = quickAdd
  editorOpen.value = true
}

// --------------------------------------------------------------------------------- export
const exporting = ref(false)
const canExport = isTauri()

async function exportAs(format: ExportFormat) {
  exporting.value = true
  try {
    const count = await exportTransactions(format, filter.value)
    if (count !== null) toast.success(`${count} transaction${count === 1 ? '' : 's'} exported`)
  } catch (e) {
    toast.error('The export failed', { description: errorMessage(e) })
  } finally {
    exporting.value = false
  }
}

defineExpose({ openEditor })
</script>

<template>
  <section class="space-y-4" aria-label="Transactions" :aria-busy="loading">
    <!-- Views and period -->
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="bg-muted inline-flex rounded-lg p-1" role="group" aria-label="View">
        <button
          v-for="(label, v) in VIEW_LABEL"
          :key="v"
          type="button"
          class="h-8 rounded-md px-3 text-sm font-medium transition-colors"
          :class="view === v ? 'bg-background shadow-sm' : 'text-muted-foreground hover:text-foreground'"
          :aria-pressed="view === v"
          @click="setView(v)"
        >
          {{ label }}
        </button>
      </div>
      <div v-if="view !== 'all'" class="flex items-center gap-1">
        <Button variant="ghost" size="icon" :aria-label="`Previous ${view}`" @click="anchor = shiftPeriod(view, anchor, -1)">
          <ChevronLeftIcon aria-hidden="true" />
        </Button>
        <span class="min-w-36 text-center text-sm font-medium" aria-live="polite">{{ periodLabel(view, anchor, settings.locale) }}</span>
        <Button variant="ghost" size="icon" :aria-label="`Next ${view}`" @click="anchor = shiftPeriod(view, anchor, 1)">
          <ChevronRightIcon aria-hidden="true" />
        </Button>
        <Button v-if="anchor !== today" variant="outline" size="sm" @click="anchor = today">Today</Button>
      </div>
    </div>

    <!-- Search, filters, actions -->
    <div class="flex flex-wrap items-center gap-2">
      <div class="min-w-48 flex-1">
        <SearchInput v-model="search" placeholder="Search payee or notes" aria-label="Search transactions" />
      </div>
      <Button variant="outline" @click="filtersOpen = true">
        <FilterIcon aria-hidden="true" />
        Filters<template v-if="activeFilters"> ({{ activeFilters }})</template>
      </Button>
      <Button v-if="!selecting" variant="outline" :disabled="!rows.length" @click="selecting = true">
        <CheckSquareIcon aria-hidden="true" /> Select
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger as-child>
          <Button variant="outline" :disabled="exporting || !canExport" :title="canExport ? undefined : 'Export works in the Android app'">
            <Spinner v-if="exporting" class="size-4" />
            <DownloadIcon v-else aria-hidden="true" />
            Export
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuLabel>Export what is shown</DropdownMenuLabel>
          <DropdownMenuItem v-for="(label, f) in EXPORT_LABEL" :key="f" @select="exportAs(f)">{{ label }}</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>

    <p v-if="filterError" class="text-destructive text-sm" role="alert">{{ filterError }}</p>

    <!-- Summary -->
    <div v-if="!firstLoad && !error" class="text-muted-foreground flex flex-wrap gap-x-4 gap-y-1 text-sm" aria-live="polite">
      <span>{{ totalCount }} transaction{{ totalCount === 1 ? '' : 's' }}</span>
      <template v-for="s in summary" :key="s.currency">
        <span>In <span class="text-emerald-600 tabular-nums dark:text-emerald-400">{{ money(s.income, s.currency) }}</span></span>
        <span>Out <span class="text-foreground tabular-nums">{{ money(s.expense, s.currency) }}</span></span>
        <span v-if="s.transfers">Transfers <span class="tabular-nums">{{ money(s.transfers, s.currency) }}</span></span>
      </template>
      <Button v-if="activeFilters || search" variant="link" size="sm" class="h-auto p-0" @click="clearFilters">Clear filters</Button>
    </div>

    <!-- Selection bar -->
    <div
      v-if="selecting"
      class="bg-background/95 sticky top-0 z-10 flex flex-wrap items-center gap-2 rounded-lg border p-2 shadow-sm backdrop-blur"
      role="toolbar"
      aria-label="Selected transactions"
    >
      <span class="px-2 text-sm font-medium" aria-live="polite">{{ selected.size }} selected</span>
      <Button variant="ghost" size="sm" @click="selectAllLoaded">Select all {{ Math.min(rows.length, 5000) }} shown</Button>
      <div class="ml-auto flex gap-2">
        <Button size="sm" :disabled="!selected.size" @click="bulkOpen = true"><PencilIcon aria-hidden="true" /> Edit</Button>
        <Button size="sm" variant="destructive" :disabled="!selected.size || deleting" @click="bulkDelete">
          <Spinner v-if="deleting" class="size-4" />
          <Trash2Icon v-else aria-hidden="true" /> Delete
        </Button>
        <Button size="sm" variant="ghost" aria-label="Stop selecting" @click="stopSelecting"><XIcon aria-hidden="true" /></Button>
      </div>
    </div>

    <!-- States -->
    <div v-if="firstLoad" class="text-muted-foreground flex items-center gap-2 py-8 text-sm" role="status">
      <Spinner class="size-4" /> Loading transactions…
    </div>
    <Alert v-else-if="error" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>Transactions could not be loaded</AlertTitle>
      <AlertDescription>
        {{ error }}
        <Button variant="outline" size="sm" class="mt-2" @click="reload">Try again</Button>
      </AlertDescription>
    </Alert>
    <div v-else-if="!rows.length" class="flex flex-col items-center gap-3 rounded-lg border border-dashed px-4 py-12 text-center">
      <ReceiptTextIcon class="text-muted-foreground size-8" aria-hidden="true" />
      <p class="font-medium">{{ activeFilters || search || view !== 'all' ? 'Nothing matches' : 'No transactions yet' }}</p>
      <p class="text-muted-foreground max-w-sm text-sm">
        <template v-if="!ledger.openAccounts.length">Add an account first, then record what you spend and earn.</template>
        <template v-else-if="activeFilters || search">Try other filters or clear them.</template>
        <template v-else>Add one with the + button, or import a bank statement.</template>
      </p>
      <Button v-if="ledger.openAccounts.length" @click="openEditor(null, true)"><PlusIcon aria-hidden="true" /> Add transaction</Button>
    </div>

    <!-- Virtual list -->
    <div v-if="!firstLoad && !error && rows.length" ref="listEl" class="relative w-full" :style="{ height: `${totalSize}px` }" role="list">
      <div
        v-for="item in virtualRows"
        :key="String(item.key)"
        :ref="measure"
        :data-index="item.index"
        class="absolute top-0 left-0 w-full"
        :style="{ transform: `translateY(${item.start - scrollMargin}px)` }"
        role="listitem"
      >
        <template v-if="lines[item.index]?.kind === 'day'">
          <h3 class="text-muted-foreground bg-background flex h-10 items-end pb-1 text-xs font-semibold tracking-wide uppercase">
            {{ dayLabel((lines[item.index] as { date: string }).date, today, settings.locale) }}
          </h3>
        </template>
        <div v-else class="grid grid-cols-1 gap-2 pb-2 md:grid-cols-2">
          <TransactionRow
            v-for="tx in (lines[item.index] as { txs: Transaction[] }).txs"
            :key="tx.id"
            :tx="tx"
            :show-account="!accountFixed"
            :selectable="selecting"
            :selected="selected.has(tx.id)"
            @open="openEditor"
            @toggle="toggle"
          />
        </div>
      </div>
    </div>
    <div v-if="loadingMore" class="text-muted-foreground flex items-center justify-center gap-2 py-4 text-sm" role="status">
      <Spinner class="size-4" /> Loading more…
    </div>

    <!-- Quick add -->
    <Button
      v-if="ledger.openAccounts.length && !selecting"
      size="icon"
      class="fixed right-4 bottom-[calc(5rem+var(--safe-bottom,0px))] z-20 size-14 rounded-full shadow-lg"
      aria-label="Add transaction"
      @click="openEditor(null, true)"
    >
      <PlusIcon class="size-6" aria-hidden="true" />
    </Button>

    <TransactionEditor v-model:open="editorOpen" :transaction="editing" :default-account-id="accountId" :quick="quick" />
    <BulkEditDialog v-model:open="bulkOpen" :ids="[...selected]" @done="stopSelecting" />

    <!-- Filters -->
    <Sheet v-model:open="filtersOpen">
      <SheetContent side="right" class="w-full overflow-y-auto pt-safe pb-safe sm:max-w-sm">
        <SheetHeader>
          <SheetTitle>Filters</SheetTitle>
          <SheetDescription>Every filter applies at once.</SheetDescription>
        </SheetHeader>
        <div class="space-y-4 px-4">
          <div v-if="!accountFixed" class="space-y-2">
            <Label for="f-account">Account</Label>
            <NativeSelect id="f-account" v-model="filters.accountId" class="w-full">
              <NativeSelectOption value="">All accounts</NativeSelectOption>
              <NativeSelectOption v-for="a in ledger.accounts" :key="a.id" :value="a.id">{{ a.name }}{{ a.archived ? ' (archived)' : '' }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="space-y-2">
            <Label for="f-category">Category</Label>
            <CategorySelect id="f-category" v-model="filters.categoryId" none-label="All categories" />
          </div>
          <div class="space-y-2">
            <Label for="f-payee">Payee</Label>
            <NativeSelect id="f-payee" v-model="filters.payeeId" class="w-full">
              <NativeSelectOption value="">All payees</NativeSelectOption>
              <NativeSelectOption v-for="p in ledger.payees" :key="p.id" :value="p.id">{{ p.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="ledger.tags.length" class="space-y-2">
            <Label for="f-tag">Tag</Label>
            <NativeSelect id="f-tag" v-model="filters.tagId" class="w-full">
              <NativeSelectOption value="">All tags</NativeSelectOption>
              <NativeSelectOption v-for="t in ledger.tags" :key="t.id" :value="t.id">{{ t.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="space-y-2">
            <Label for="f-cleared">Status</Label>
            <NativeSelect id="f-cleared" v-model="filters.cleared" class="w-full">
              <NativeSelectOption value="">Any status</NativeSelectOption>
              <NativeSelectOption v-for="(label, value) in CLEARED_LABEL" :key="value" :value="value">{{ label }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="view === 'all'" class="grid grid-cols-2 gap-3">
            <div class="space-y-2">
              <Label for="f-from">From</Label>
              <Input id="f-from" v-model="filters.fromDate" type="date" />
            </div>
            <div class="space-y-2">
              <Label for="f-to">To</Label>
              <Input id="f-to" v-model="filters.toDate" type="date" />
            </div>
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div class="space-y-2">
              <Label for="f-min">Amount from ({{ filterCurrency }})</Label>
              <Input id="f-min" v-model="filters.minAmount" inputmode="decimal" placeholder="-5000" />
            </div>
            <div class="space-y-2">
              <Label for="f-max">to</Label>
              <Input id="f-max" v-model="filters.maxAmount" inputmode="decimal" placeholder="0" />
            </div>
          </div>
          <p class="text-muted-foreground text-xs">Money out is negative: “from −5000 to 0” finds spending up to 5,000.</p>
        </div>
        <SheetFooter>
          <Button variant="outline" @click="clearFilters">Clear all</Button>
          <Button @click="filtersOpen = false">Show results</Button>
        </SheetFooter>
      </SheetContent>
    </Sheet>
  </section>
</template>
