<script setup lang="ts">
import { FileUpIcon } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { errorMessage } from '@/services/db'
import { chooseRateFile, RATE_LAYOUT_LABEL, rateImportApi, type RateImportOptions, type RateImportPreview, type RateLayout } from '@/services/rates'
import { DATE_ORDER_LABEL, type DateOrder, type PickedStatement } from '@/services/statements'
import { useLedgerStore } from '@/stores/ledger'

/**
 * Load exchange rates from a CSV file picked by hand (RBI or ECB reference rates, or a list).
 * Shows what the file holds and what saving would change; nothing is saved until Import.
 */
defineProps<{ open: boolean }>()
const emit = defineEmits<{ 'update:open': [open: boolean]; imported: [] }>()

const ledger = useLedgerStore()
const file = ref<PickedStatement | null>(null)
const options = ref<RateImportOptions>({})
const preview = ref<RateImportPreview | null>(null)
const loading = ref(false)
const saving = ref(false)
const error = ref<string | null>(null)

const quoteChoices = computed(() => ledger.currencies.filter((c) => !c.isBase).map((c) => c.code).sort())

function close() {
  if (saving.value) return
  emit('update:open', false)
}

async function load() {
  if (!file.value) return
  loading.value = true
  error.value = null
  try {
    preview.value = await rateImportApi.preview(file.value, options.value)
  } catch (e) {
    preview.value = null
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

async function pick() {
  error.value = null
  try {
    const picked = await chooseRateFile()
    if (!picked) return
    file.value = picked
    options.value = {}
    await load()
  } catch (e) {
    error.value = errorMessage(e)
  }
}

function setLayout(layout: string) {
  options.value = { ...options.value, layout: layout as RateLayout }
  void load()
}

function setOrder(order: string) {
  options.value = { ...options.value, dateOrder: order as DateOrder }
  void load()
}

function setQuote(code: string) {
  options.value = { ...options.value, quoteCurrency: code }
  void load()
}

function setUnits(code: string, units: number) {
  options.value = { ...options.value, units: { ...(options.value.units ?? {}), [code]: units } }
  void load()
}

function setIncludeDisabled(on: boolean | 'indeterminate') {
  options.value = { ...options.value, includeDisabled: on === true }
  void load()
}

async function commit() {
  if (!file.value || !preview.value) return
  saving.value = true
  error.value = null
  try {
    const r = await rateImportApi.commit(file.value, options.value)
    toast.success('Rates imported', {
      description: `${r.added} added, ${r.replaced} replaced, ${r.unchanged} already saved${r.enabled.length ? `; switched on ${r.enabled.join(', ')}` : ''}.`,
    })
    await ledger.changed()
    emit('imported')
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

watch(
  () => file.value,
  () => {
    if (!file.value) preview.value = null
  },
)

const changes = computed(() => (preview.value ? preview.value.newCount + preview.value.replaceCount : 0))
</script>

<template>
  <Dialog :open="open" @update:open="(o) => (o ? emit('update:open', true) : close())">
    <DialogContent class="max-h-[92dvh] overflow-y-auto sm:max-w-2xl">
      <DialogHeader>
        <DialogTitle>Import exchange rates</DialogTitle>
        <DialogDescription>
          Open a CSV file you downloaded, such as RBI or ECB reference rates. Cuneva reads it on this device; nothing is fetched online. Nothing is saved until you choose Import.
        </DialogDescription>
      </DialogHeader>

      <div class="space-y-4">
        <div class="flex flex-wrap items-center gap-2">
          <Button variant="outline" :disabled="loading || saving" @click="pick"><FileUpIcon aria-hidden="true" /> {{ file ? 'Choose another file' : 'Choose a file' }}</Button>
          <span v-if="file" class="text-muted-foreground truncate text-sm">{{ file.fileName }}</span>
        </div>

        <div v-if="loading" class="text-muted-foreground flex items-center gap-2 text-sm" role="status"><Spinner class="size-4" /> Reading the file…</div>
        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>

        <template v-if="preview && !loading">
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div class="space-y-1 sm:col-span-2">
              <Label for="rate-layout">The file is</Label>
              <NativeSelect id="rate-layout" :model-value="preview.layout" class="w-full" @update:model-value="(v) => setLayout(String(v))">
                <NativeSelectOption v-for="(label, value) in RATE_LAYOUT_LABEL" :key="value" :value="value">{{ label }}</NativeSelectOption>
              </NativeSelect>
            </div>
            <div class="space-y-1">
              <Label for="rate-order">Dates are written</Label>
              <NativeSelect id="rate-order" :model-value="preview.dateOrder" class="w-full" @update:model-value="(v) => setOrder(String(v))">
                <NativeSelectOption v-for="(label, value) in DATE_ORDER_LABEL" :key="value" :value="value">{{ label }}</NativeSelectOption>
              </NativeSelect>
            </div>
            <div v-if="preview.layout === 'cross'" class="space-y-1">
              <Label for="rate-quote">Columns are per 1</Label>
              <NativeSelect id="rate-quote" :model-value="preview.quoteCurrency ?? 'EUR'" class="w-full" @update:model-value="(v) => setQuote(String(v))">
                <NativeSelectOption v-for="c in quoteChoices" :key="c" :value="c">{{ c }}</NativeSelectOption>
              </NativeSelect>
            </div>
          </div>

          <p class="text-sm" aria-live="polite">
            <strong>{{ preview.total }}</strong> rate{{ preview.total === 1 ? '' : 's' }} in {{ preview.baseCurrency }}: {{ preview.newCount }} new,
            {{ preview.replaceCount }} replacing a saved rate, {{ preview.sameCount }} already saved.
          </p>

          <ul v-if="preview.currencies.length" class="divide-y rounded-md border text-sm">
            <li v-for="c in preview.currencies" :key="c.currency" class="flex flex-wrap items-center justify-between gap-2 px-3 py-2">
              <span><span class="font-medium">{{ c.currency }}</span> · {{ c.count }} day{{ c.count === 1 ? '' : 's' }}, {{ c.firstDate }} to {{ c.lastDate }}</span>
              <NativeSelect
                v-if="preview.layout === 'perUnit'"
                :model-value="c.units"
                class="w-36"
                :aria-label="`${c.currency}: values are for`"
                @update:model-value="(v) => setUnits(c.currency, Number(v))"
              >
                <NativeSelectOption :value="1">per 1 {{ c.currency }}</NativeSelectOption>
                <NativeSelectOption :value="100">per 100 {{ c.currency }}</NativeSelectOption>
              </NativeSelect>
            </li>
          </ul>

          <div v-if="preview.notEnabled.length" class="flex items-start gap-2 text-sm">
            <Checkbox id="rate-disabled" :model-value="!!options.includeDisabled" @update:model-value="setIncludeDisabled" />
            <Label for="rate-disabled" class="leading-snug font-normal">
              Also import {{ preview.notEnabled.join(', ') }} and switch {{ preview.notEnabled.length === 1 ? 'it' : 'them' }} on (not switched on now)
            </Label>
          </div>
          <p v-if="preview.unknown.length" class="text-muted-foreground text-sm">Not read as currencies: {{ preview.unknown.join(', ') }}.</p>

          <details v-if="preview.rows.length" class="rounded-md border">
            <summary class="cursor-pointer px-3 py-2 text-sm font-medium">Show the rates ({{ Math.min(preview.rows.length, preview.total) }} newest)</summary>
            <ul class="max-h-60 divide-y overflow-y-auto text-sm">
              <li v-for="r in preview.rows" :key="`${r.currency}-${r.date}`" class="flex flex-wrap justify-between gap-2 px-3 py-1.5 tabular-nums">
                <span>{{ r.date }} · {{ r.currency }}</span>
                <span>
                  {{ r.rate }}
                  <span v-if="r.change === 'replaces'" class="text-muted-foreground">(was {{ r.previous }})</span>
                  <span v-else-if="r.change === 'same'" class="text-muted-foreground">(saved)</span>
                </span>
              </li>
            </ul>
          </details>

          <details v-if="preview.skippedCount" class="rounded-md border">
            <summary class="cursor-pointer px-3 py-2 text-sm font-medium">{{ preview.skippedCount }} line{{ preview.skippedCount === 1 ? '' : 's' }} skipped</summary>
            <ul class="max-h-40 overflow-y-auto px-3 py-2 text-sm">
              <li v-for="s in preview.skipped" :key="`${s.line}-${s.reason}`">Line {{ s.line }}: {{ s.reason }}</li>
            </ul>
          </details>
        </template>
      </div>

      <DialogFooter>
        <Button variant="ghost" :disabled="saving" @click="close">Cancel</Button>
        <Button :disabled="!preview || !changes || saving || loading" @click="commit">
          <Spinner v-if="saving" class="size-4" />
          Import {{ changes || '' }} rate{{ changes === 1 ? '' : 's' }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
