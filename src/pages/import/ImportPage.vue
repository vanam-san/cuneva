<script setup lang="ts">
import {
  CircleAlertIcon,
  DownloadIcon,
  FileSpreadsheetIcon,
  FileUpIcon,
  FolderOpenIcon,
  HistoryIcon,
  InfoIcon,
  RefreshCwIcon,
  TriangleAlertIcon,
  Undo2Icon,
} from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { useConfirm } from '@/composables/useConfirm'
import { isTauri } from '@/composables/usePlatform'
import { errorMessage } from '@/services/db'
import {
  chooseStatement,
  CSV_FIELDS,
  DATE_ORDER_LABEL,
  DECIMAL_LABEL,
  ENCODING_LABEL,
  EXPORT_LABEL,
  exportTransactions,
  FORMAT_LABEL,
  saveCsvTemplate,
  STATUS_LABEL,
  statementApi,
  TEMPLATE_COLUMNS,
  type CsvField,
  type DateOrder,
  type DecimalSep,
  type ExportFormat,
  type ImportBatch,
  type ImportOptions,
  type ImportPreview,
  type PickedStatement,
  type PreviewRow,
  type StatementFormat,
} from '@/services/statements'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

const ledger = useLedgerStore()
const confirm = useConfirm()
const available = isTauri()
const ROWS_SHOWN = 1000

onMounted(async () => {
  await ledger.load()
  if (!accountId.value) accountId.value = ledger.openAccounts[0]?.id ?? ''
  if (available) await loadHistory()
})

// ----------------------------------------------------------------------------- the file
const accountId = ref('')
const file = ref<PickedStatement | null>(null)
const options = ref<ImportOptions>({})
const preview = ref<ImportPreview | null>(null)
const include = ref(new Set<number>())
const working = ref(false)
const problem = ref<string | null>(null)

const currency = computed(() => preview.value?.accountCurrency ?? ledger.accountCurrency(accountId.value))
const money = (minor: number) => formatMoney(minor, currency.value, preview.value?.currencyDecimals ?? ledger.decimals(currency.value))

/** "Rules: Food delivery → Swiggy, Food" for a row the rules change. */
function ruleChange(r: PreviewRow): string {
  const set = [
    r.rulePayeeId ? ledger.payeeById.get(r.rulePayeeId)?.name : null,
    r.ruleCategoryId ? ledger.categoryById.get(r.ruleCategoryId)?.name : null,
    ...r.ruleTagIds.map((t) => ledger.tagById.get(t)?.name),
  ].filter(Boolean)
  return `${r.ruleNames.length === 1 ? 'Rule' : 'Rules'} ${r.ruleNames.join(', ')} → ${set.join(', ')}`
}

/** "Groceries · home, weekly": the category and tags the file gives a row. */
function fileLabels(r: PreviewRow): string {
  return [r.categoryId ? ledger.categoryById.get(r.categoryId)?.name : null, r.tagIds.map((t) => ledger.tagById.get(t)?.name).filter(Boolean).join(', ')]
    .filter(Boolean)
    .join(' · ')
}

async function choose() {
  problem.value = null
  try {
    const picked = await chooseStatement()
    if (!picked) return
    file.value = picked
    options.value = {}
    await runPreview()
  } catch (e) {
    problem.value = errorMessage(e)
  }
}

async function runPreview() {
  if (!file.value || !accountId.value) return
  working.value = true
  problem.value = null
  try {
    const p = await statementApi.preview(file.value, accountId.value, options.value)
    preview.value = p
    include.value = new Set(p.rows.filter((r) => r.include).map((r) => r.index))
  } catch (e) {
    preview.value = null
    problem.value = errorMessage(e)
  } finally {
    working.value = false
  }
}

function startOver() {
  file.value = null
  preview.value = null
  options.value = {}
  problem.value = null
}

function setOption<K extends keyof ImportOptions>(key: K, value: ImportOptions[K]) {
  options.value = { ...options.value, [key]: value }
  void runPreview()
}

function setColumn(field: CsvField, value: string) {
  const base = options.value.csv ?? preview.value?.csv?.mapping ?? {}
  options.value = { ...options.value, csv: { ...base, [field]: value === '' ? null : Number(value) } }
  void runPreview()
}

const columnNames = computed(() => {
  const info = preview.value?.csv
  if (!info) return []
  return Array.from({ length: info.columns }, (_, i) => (info.hasHeader && info.headers[i] ? info.headers[i]! : `Column ${i + 1}`))
})

function columnOf(field: CsvField): string {
  const mapping = options.value.csv ?? preview.value?.csv?.mapping
  const value = mapping?.[field]
  return typeof value === 'number' ? String(value) : ''
}

function toggleRow(index: number) {
  const next = new Set(include.value)
  if (next.has(index)) next.delete(index)
  else next.add(index)
  include.value = next
}

function includeAllPossible() {
  const next = new Set(include.value)
  preview.value?.rows.filter((r) => r.status === 'possible').forEach((r) => next.add(r.index))
  include.value = next
}

const chosenTotal = computed(() => preview.value?.rows.filter((r) => include.value.has(r.index)).reduce((sum, r) => sum + r.amount, 0) ?? 0)
const canImport = computed(() => !!preview.value && !preview.value.currencyMismatch && include.value.size > 0 && !working.value)

async function commit() {
  if (!file.value || !preview.value) return
  working.value = true
  problem.value = null
  try {
    const result = await statementApi.commit(file.value, accountId.value, options.value, [...include.value].sort((a, b) => a - b))
    await ledger.changed()
    toast.success(`${result.imported} transaction${result.imported === 1 ? '' : 's'} imported`, {
      description: [
        result.payeesCreated ? `${result.payeesCreated} new payee${result.payeesCreated === 1 ? '' : 's'} added.` : '',
        result.rulesApplied ? `Rules filled in ${result.rulesApplied}.` : '',
      ].filter(Boolean).join(' ') || undefined,
    })
    startOver()
    await loadHistory()
  } catch (e) {
    problem.value = errorMessage(e)
  } finally {
    working.value = false
  }
}

// ---------------------------------------------------------------------------- history
const batches = ref<ImportBatch[]>([])
const historyError = ref<string | null>(null)
const undoing = ref<string | null>(null)

async function loadHistory() {
  historyError.value = null
  try {
    batches.value = await statementApi.batches()
  } catch (e) {
    historyError.value = errorMessage(e)
  }
}

async function undo(batch: ImportBatch) {
  const ok = await confirm({
    title: `Undo the import of “${batch.fileName}”?`,
    description: `The ${batch.remaining} transaction${batch.remaining === 1 ? '' : 's'} still in the ledger from this file are deleted. Payees it added stay.`,
    confirmLabel: 'Undo import',
    destructive: true,
  })
  if (!ok) return
  undoing.value = batch.id
  try {
    let result = await statementApi.undo(batch.id)
    if (result.needsConfirmation) {
      const again = await confirm({
        title: 'Some of these are reconciled',
        description: `${result.needsConfirmation} transaction${result.needsConfirmation === 1 ? ' is' : 's are'} reconciled with a bank statement. Delete them anyway? Your reconciled balance will change.`,
        confirmLabel: 'Delete them too',
        destructive: true,
      })
      if (!again) return
      result = await statementApi.undo(batch.id, true)
    }
    await ledger.changed()
    toast.success(`Import undone: ${result.deleted} deleted`)
    await loadHistory()
  } catch (e) {
    toast.error('The import was not undone', { description: errorMessage(e) })
  } finally {
    undoing.value = null
  }
}

const accountName = (id: string) => ledger.accountById.get(id)?.name ?? 'Deleted account'
const when = (iso: string) => new Date(iso).toLocaleString()

// --------------------------------------------------------------------------- template
const savingTemplate = ref(false)
async function saveTemplate() {
  savingTemplate.value = true
  try {
    if (await saveCsvTemplate()) toast.success('Template saved', { description: 'Fill it in, then import it here.' })
  } catch (e) {
    toast.error('The template was not saved', { description: errorMessage(e) })
  } finally {
    savingTemplate.value = false
  }
}

// ----------------------------------------------------------------------------- export
const exporting = ref(false)
async function exportAll(format: ExportFormat) {
  exporting.value = true
  try {
    const count = await exportTransactions(format, {})
    if (count !== null) toast.success(`${count} transaction${count === 1 ? '' : 's'} exported`)
  } catch (e) {
    toast.error('The export failed', { description: errorMessage(e) })
  } finally {
    exporting.value = false
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Import" description="Bring in bank statements, and export your transactions." :icon="FileUpIcon" />

    <Alert v-if="!available">
      <InfoIcon aria-hidden="true" />
      <AlertTitle>Browser preview</AlertTitle>
      <AlertDescription>Import and export work only in the Android app.</AlertDescription>
    </Alert>

    <!-- Step 1: account and file -->
    <Card>
      <CardHeader>
        <CardTitle class="text-base">Import a bank statement</CardTitle>
        <CardDescription>
          CSV, OFX/QFX, QIF, CAMT.053 and MT940. You see every row before anything is saved, and an import can be undone.
        </CardDescription>
      </CardHeader>
      <CardContent class="space-y-4">
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-end">
          <div class="space-y-2">
            <Label for="imp-account">Into account</Label>
            <NativeSelect id="imp-account" v-model="accountId" class="w-full" :disabled="!!preview || working" @change="preview && runPreview()">
              <NativeSelectOption v-for="a in ledger.openAccounts" :key="a.id" :value="a.id">{{ a.name }} ({{ a.currency }})</NativeSelectOption>
            </NativeSelect>
          </div>
          <Button :disabled="!available || !accountId || working" @click="choose">
            <Spinner v-if="working && !preview" class="size-4" />
            <FolderOpenIcon v-else aria-hidden="true" />
            {{ file ? 'Choose another file' : 'Choose a statement file' }}
          </Button>
        </div>
        <p v-if="!ledger.openAccounts.length && ledger.loaded" class="text-muted-foreground text-sm">Add an account first.</p>
        <details class="rounded-md border p-3 text-sm">
          <summary class="cursor-pointer font-medium">Make your own file from a template</summary>
          <div class="text-muted-foreground mt-2 space-y-2">
            <p>
              The template has the columns
              <span class="text-foreground">{{ TEMPLATE_COLUMNS.join(', ') }}</span>. Fill it in a spreadsheet app, save it as CSV, then import it
              here. Its two example rows are never imported.
            </p>
            <ul class="list-disc space-y-1 pl-5">
              <li>Dates as 2026-01-31. Amounts with a decimal point; money out is negative.</li>
              <li>Category as written in Cuneva, either “Group: Category” or just the category. Unknown ones import uncategorised.</li>
              <li>Tags separated by commas or semicolons. Leave Currency empty for the account’s currency.</li>
              <li>A file exported from Cuneva imports too: each row goes only to its own account, and transfers and splits are skipped. To move everything to another phone, use a backup instead.</li>
            </ul>
            <Button variant="outline" size="sm" :disabled="!available || savingTemplate" @click="saveTemplate">
              <Spinner v-if="savingTemplate" class="size-4" />
              <FileSpreadsheetIcon v-else aria-hidden="true" />
              Save the CSV template
            </Button>
          </div>
        </details>
        <Alert v-if="problem" variant="destructive">
          <CircleAlertIcon aria-hidden="true" />
          <AlertTitle>{{ preview ? 'Not imported' : 'This file cannot be read' }}</AlertTitle>
          <AlertDescription>{{ problem }}</AlertDescription>
        </Alert>
      </CardContent>
    </Card>

    <!-- Step 2: what was detected -->
    <Card v-if="preview">
      <CardHeader>
        <CardTitle class="flex flex-wrap items-center gap-2 text-base">
          {{ preview.fileName }}
          <Badge variant="secondary">{{ FORMAT_LABEL[preview.format] }}</Badge>
          <Badge variant="outline">{{ ENCODING_LABEL[preview.encoding] }}</Badge>
          <Spinner v-if="working" class="size-4" />
        </CardTitle>
        <CardDescription>This is what Cuneva found. Change anything that looks wrong; the preview updates.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-4">
        <Alert v-if="preview.currencyMismatch" variant="destructive">
          <TriangleAlertIcon aria-hidden="true" />
          <AlertTitle>Different currency</AlertTitle>
          <AlertDescription>
            The statement is in {{ preview.fileCurrency }} but the account is in {{ preview.accountCurrency }}. Choose an account in
            {{ preview.fileCurrency }}.
          </AlertDescription>
        </Alert>
        <Alert v-for="w in preview.warnings" :key="w">
          <InfoIcon aria-hidden="true" />
          <AlertDescription>{{ w }}</AlertDescription>
        </Alert>

        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
          <div class="space-y-2">
            <Label for="imp-format">File type</Label>
            <NativeSelect id="imp-format" :model-value="preview.format" class="w-full" @update:model-value="(v) => setOption('format', v as StatementFormat)">
              <NativeSelectOption v-for="(label, f) in FORMAT_LABEL" :key="f" :value="f">{{ label }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="space-y-2">
            <Label for="imp-dates">Dates are written</Label>
            <NativeSelect id="imp-dates" :model-value="preview.dateOrder" class="w-full" @update:model-value="(v) => setOption('dateOrder', v as DateOrder)">
              <NativeSelectOption v-for="(label, o) in DATE_ORDER_LABEL" :key="o" :value="o">
                {{ label }}{{ preview.dateOrders.length > 1 && preview.dateOrders.includes(o) ? ' (fits)' : '' }}
              </NativeSelectOption>
            </NativeSelect>
            <p v-if="preview.dateOrders.length > 1" class="text-xs text-amber-700 dark:text-amber-400">More than one order fits these dates: check them.</p>
          </div>
          <div class="space-y-2">
            <Label for="imp-decimal">Amounts are written</Label>
            <NativeSelect id="imp-decimal" :model-value="preview.decimal" class="w-full" @update:model-value="(v) => setOption('decimal', v as DecimalSep)">
              <NativeSelectOption v-for="(label, d) in DECIMAL_LABEL" :key="d" :value="d">{{ label }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="flex items-center gap-3 sm:pt-7">
            <Switch id="imp-invert" :model-value="!!options.invert" @update:model-value="(v: boolean) => setOption('invert', v)" />
            <Label for="imp-invert" class="leading-snug">Flip signs (spending is shown as positive)</Label>
          </div>
        </div>

        <!-- CSV columns -->
        <div v-if="preview.csv" class="space-y-3">
          <h3 class="text-sm font-semibold">
            Columns
            <Badge variant="outline" class="ml-1 font-normal">
              {{ preview.csv.mappingSource === 'saved' ? 'Saved for this account' : preview.csv.mappingSource === 'guessed' ? 'Guessed' : 'Your choice' }}
            </Badge>
          </h3>
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            <div v-for="f in CSV_FIELDS" :key="f.field" class="space-y-1">
              <Label :for="`col-${f.field}`">{{ f.label }}</Label>
              <NativeSelect :id="`col-${f.field}`" :model-value="columnOf(f.field)" class="w-full" @update:model-value="(v) => setColumn(f.field, String(v ?? ''))">
                <NativeSelectOption value="">Not in this file</NativeSelectOption>
                <NativeSelectOption v-for="(name, i) in columnNames" :key="i" :value="String(i)">{{ name }}</NativeSelectOption>
              </NativeSelect>
              <p class="text-muted-foreground text-xs">{{ f.hint }}</p>
            </div>
          </div>
          <div class="overflow-x-auto rounded-md border">
            <table class="w-full text-xs">
              <caption class="sr-only">First lines of the file</caption>
              <thead class="bg-muted/50">
                <tr>
                  <th v-for="(name, i) in columnNames" :key="i" scope="col" class="px-2 py-1 text-left font-medium whitespace-nowrap">{{ name }}</th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="(row, r) in preview.csv.sample" :key="r" class="border-t">
                  <td v-for="(cell, i) in row" :key="i" class="max-w-48 truncate px-2 py-1 whitespace-nowrap">{{ cell }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- Step 3: the rows -->
    <Card v-if="preview">
      <CardHeader>
        <CardTitle class="text-base">Transactions in the file</CardTitle>
        <CardDescription aria-live="polite">
          {{ preview.newCount }} new · {{ preview.duplicateCount }} already imported · {{ preview.possibleCount }} possible duplicate{{ preview.possibleCount === 1 ? '' : 's' }}
          <template v-if="preview.skipped.length"> · {{ preview.skipped.length }} line{{ preview.skipped.length === 1 ? '' : 's' }} skipped</template>
        </CardDescription>
      </CardHeader>
      <CardContent class="space-y-4">
        <details v-if="preview.skipped.length" class="rounded-md border p-3 text-sm">
          <summary class="cursor-pointer font-medium">Skipped lines and why</summary>
          <ul class="text-muted-foreground mt-2 space-y-1">
            <li v-for="s in preview.skipped.slice(0, 200)" :key="`${s.line}-${s.reason}`">Line {{ s.line }}: {{ s.reason }}</li>
          </ul>
        </details>

        <Alert v-if="preview.unknownCategories.length || preview.unknownTags.length">
          <InfoIcon aria-hidden="true" />
          <AlertTitle>Some names are not in Cuneva</AlertTitle>
          <AlertDescription>
            <p v-if="preview.unknownCategories.length">
              Categories: {{ preview.unknownCategories.join(', ') }}. Those rows import without a category; your rules may still fill one in.
            </p>
            <p v-if="preview.unknownTags.length">Tags: {{ preview.unknownTags.join(', ') }}. They are left off.</p>
            <p>To keep them, add them in Categories or Tags first, then check again.</p>
          </AlertDescription>
        </Alert>

        <div v-if="preview.possibleCount" class="flex flex-wrap items-center gap-2 text-sm">
          <span class="text-muted-foreground">Possible duplicates have the same amount within three days of a transaction you already have. They are left out unless you tick them.</span>
          <Button variant="outline" size="sm" @click="includeAllPossible">Include all possible duplicates</Button>
        </div>

        <ul class="divide-y rounded-md border" aria-label="Rows to import">
          <li v-for="r in preview.rows.slice(0, ROWS_SHOWN)" :key="r.index" class="flex items-center gap-3 px-3 py-2" :class="r.status === 'duplicate' || r.status === 'otherCurrency' ? 'opacity-60' : ''">
            <Checkbox
              :model-value="include.has(r.index)"
              :disabled="r.status === 'duplicate' || r.status === 'otherCurrency' || preview.currencyMismatch"
              :aria-label="`Import line ${r.line}: ${r.payee ?? r.notes}, ${money(r.amount)}`"
              @update:model-value="toggleRow(r.index)"
            />
            <div class="min-w-0 flex-1">
              <p class="truncate text-sm">{{ r.payee || r.notes || '—' }}</p>
              <p class="text-muted-foreground truncate text-xs">
                {{ r.date }}<template v-if="r.payee && r.notes"> · {{ r.notes }}</template>
                <template v-if="r.matchDate"> · matches one on {{ r.matchDate }}</template>
                <template v-if="r.currency"> · in {{ r.currency }}</template>
              </p>
              <p v-if="r.categoryId || r.tagIds.length" class="text-muted-foreground truncate text-xs">{{ fileLabels(r) }}</p>
              <p v-if="r.ruleNames.length" class="text-primary truncate text-xs">
                {{ ruleChange(r) }}
              </p>
            </div>
            <Badge v-if="r.status !== 'new'" :variant="r.status === 'possible' ? 'secondary' : 'outline'">{{ STATUS_LABEL[r.status] }}</Badge>
            <span class="text-sm font-medium tabular-nums" :class="r.amount > 0 ? 'text-emerald-600 dark:text-emerald-400' : ''">{{ money(r.amount) }}</span>
          </li>
        </ul>
        <p v-if="preview.rows.length > ROWS_SHOWN" class="text-muted-foreground text-sm">
          Showing the first {{ ROWS_SHOWN }} of {{ preview.rows.length }} rows; the choices above apply to all of them.
        </p>

        <div class="flex flex-wrap items-center justify-between gap-3">
          <p class="text-sm" aria-live="polite">
            <strong>{{ include.size }}</strong> to import, net <span class="tabular-nums">{{ money(chosenTotal) }}</span>
          </p>
          <div class="flex gap-2">
            <Button variant="ghost" :disabled="working" @click="startOver">Cancel</Button>
            <Button variant="outline" :disabled="working" @click="runPreview"><RefreshCwIcon aria-hidden="true" /> Check again</Button>
            <Button :disabled="!canImport" @click="commit">
              <Spinner v-if="working" class="size-4" />
              Import {{ include.size }}
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- History -->
    <Card v-if="available">
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base"><HistoryIcon class="size-4" aria-hidden="true" /> Past imports</CardTitle>
        <CardDescription>Undo removes the transactions an import added.</CardDescription>
      </CardHeader>
      <CardContent>
        <p v-if="historyError" class="text-destructive text-sm" role="alert">{{ historyError }}</p>
        <p v-else-if="!batches.length" class="text-muted-foreground text-sm">No imports yet.</p>
        <ul v-else class="divide-y">
          <li v-for="b in batches" :key="b.id" class="flex flex-wrap items-center justify-between gap-3 py-3">
            <div class="min-w-0">
              <p class="flex flex-wrap items-center gap-2 text-sm font-medium">
                {{ b.fileName }}
                <Badge variant="outline">{{ FORMAT_LABEL[b.source] ?? b.source }}</Badge>
                <Badge v-if="b.undoneAt" variant="secondary">Undone</Badge>
              </p>
              <p class="text-muted-foreground text-xs">
                {{ accountName(b.accountId) }} · {{ when(b.createdAt) }} · {{ b.rowCount }} imported
                <template v-if="!b.undoneAt && b.remaining !== b.rowCount"> · {{ b.remaining }} still here</template>
              </p>
            </div>
            <Button v-if="!b.undoneAt && b.remaining > 0" variant="outline" size="sm" :disabled="undoing === b.id" @click="undo(b)">
              <Spinner v-if="undoing === b.id" class="size-4" />
              <Undo2Icon v-else aria-hidden="true" /> Undo
            </Button>
          </li>
        </ul>
      </CardContent>
    </Card>

    <!-- Export -->
    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base"><DownloadIcon class="size-4" aria-hidden="true" /> Export transactions</CardTitle>
        <CardDescription>
          Every transaction, to a place you choose. To export only some, filter the Transactions list and use its Export button.
        </CardDescription>
      </CardHeader>
      <CardContent class="flex flex-wrap gap-2">
        <Button v-for="(label, f) in EXPORT_LABEL" :key="f" variant="outline" :disabled="!available || exporting" @click="exportAll(f)">
          {{ label }}
        </Button>
      </CardContent>
    </Card>
  </div>
</template>
