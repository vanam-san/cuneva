<script setup lang="ts">
import { ChevronDownIcon, FileUpIcon, InfoIcon, PlusIcon, Trash2Icon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import RateImportDialog from '@/components/ledger/RateImportDialog.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { isTauri } from '@/composables/usePlatform'
import { normalizeRate } from '@/lib/money'
import { todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type ExchangeRate } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

/**
 * Settings › Currency (Phase 7): switch currencies on, keep a dated history of manual rates
 * into the base currency, and load rates from a downloaded file. Nothing is fetched online.
 */
const api = ledgerBackend()
const ledger = useLedgerStore()
const confirm = useConfirm()
const preview = api.kind === 'preview'

const rates = ref<ExchangeRate[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const busy = ref(false)
const adding = ref('')
const open = ref<string | null>(null)
const importOpen = ref(false)
const form = ref<Record<string, { date: string; rate: string; error: string | null }>>({})

const base = computed(() => ledger.currencyByCode.get(ledger.baseCurrency))
const others = computed(() => ledger.enabledCurrencies.filter((c) => !c.isBase))
const disabled = computed(() => ledger.currencies.filter((c) => !c.enabled).sort((a, b) => a.code.localeCompare(b.code)))
const inUse = computed(() => {
  const counts = new Map<string, number>()
  for (const a of ledger.accounts) counts.set(a.currency, (counts.get(a.currency) ?? 0) + 1)
  return counts
})

function ratesOf(code: string) {
  return rates.value.filter((r) => r.fromCurrency === code && r.toCurrency === ledger.baseCurrency)
}

function formFor(code: string) {
  return (form.value[code] ??= { date: todayIso(), rate: '', error: null })
}

async function refresh() {
  loading.value = true
  error.value = null
  try {
    await ledger.load(true)
    rates.value = await api.rateList()
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

onMounted(refresh)

async function enable() {
  if (!adding.value) return
  busy.value = true
  try {
    await api.currencySetEnabled(adding.value, true)
    open.value = adding.value
    adding.value = ''
    await ledger.changed()
  } catch (e) {
    toast.error('Could not switch the currency on', { description: errorMessage(e) })
  } finally {
    busy.value = false
  }
}

async function disable(code: string) {
  const ok = await confirm({
    title: `Switch ${code} off?`,
    description: 'It is no longer offered for new accounts and transactions. Its saved rates are kept, and you can switch it on again.',
    confirmLabel: 'Switch off',
  })
  if (!ok) return
  try {
    await api.currencySetEnabled(code, false)
    await ledger.changed()
  } catch (e) {
    toast.error('Could not switch the currency off', { description: errorMessage(e) })
  }
}

async function addRate(code: string) {
  const f = formFor(code)
  f.error = null
  let rate: string
  try {
    rate = normalizeRate(f.rate)
  } catch (e) {
    f.error = errorMessage(e)
    return
  }
  try {
    await api.rateSet({ fromCurrency: code, date: f.date, rate })
    f.rate = ''
    rates.value = await api.rateList()
    await ledger.changed()
  } catch (e) {
    f.error = errorMessage(e)
  }
}

async function removeRate(r: ExchangeRate) {
  const ok = await confirm({
    title: `Delete the ${r.fromCurrency} rate for ${r.date}?`,
    description: 'Amounts on and after that day then use the rate saved before it, if any.',
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (!ok) return
  try {
    await api.rateDelete(r.id)
    rates.value = await api.rateList()
    await ledger.changed()
  } catch (e) {
    toast.error('Could not delete the rate', { description: errorMessage(e) })
  }
}

/** "1 USD = ₹83.20" with the rate's own digits. */
function rateText(code: string, rate: string) {
  return `1 ${code} = ${base.value?.symbol ?? ''}${rate}`
}
</script>

<template>
  <div class="space-y-6">
    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Base currency</CardTitle>
        <CardDescription>
          Budgets, reports and net worth are in {{ base?.name ?? ledger.baseCurrency }} ({{ ledger.baseCurrency }}). Amounts in another currency are converted with the
          rate in effect on their own date: the latest rate saved on or before that day. Rupee amounts are shown in Indian style, such as ₹1,23,456.78.
        </CardDescription>
      </CardHeader>
    </Card>

    <Card>
      <CardHeader class="flex flex-row flex-wrap items-start justify-between gap-3">
        <div class="space-y-1.5">
          <CardTitle class="text-base">Other currencies</CardTitle>
          <CardDescription>Switch on the currencies you use, then enter their rates by hand or load them from a downloaded file. Cuneva never looks rates up online.</CardDescription>
        </div>
        <Button variant="outline" size="sm" :disabled="!isTauri()" :title="isTauri() ? undefined : 'Needs the Android app'" @click="importOpen = true">
          <FileUpIcon aria-hidden="true" /> Import rates from a file
        </Button>
      </CardHeader>
      <CardContent class="space-y-4">
        <div v-if="loading" class="text-muted-foreground flex items-center gap-2 text-sm"><Spinner class="size-4" /> Loading currencies…</div>
        <p v-else-if="error" class="text-destructive text-sm" role="alert">{{ error }} <Button variant="link" size="sm" @click="refresh">Try again</Button></p>
        <template v-else>
          <form class="flex flex-wrap items-end gap-2" @submit.prevent="enable">
            <div class="min-w-0 flex-1 space-y-2">
              <Label for="currency-add">Switch on a currency</Label>
              <NativeSelect id="currency-add" v-model="adding" class="w-full">
                <NativeSelectOption value="">Choose…</NativeSelectOption>
                <NativeSelectOption v-for="c in disabled" :key="c.code" :value="c.code">{{ c.code }} — {{ c.name }}</NativeSelectOption>
              </NativeSelect>
            </div>
            <Button type="submit" :disabled="!adding || busy"><PlusIcon aria-hidden="true" /> Switch on</Button>
          </form>

          <p v-if="!others.length" class="text-muted-foreground text-sm">Only {{ ledger.baseCurrency }} is switched on.</p>
          <ul v-else class="divide-y rounded-lg border">
            <li v-for="c in others" :key="c.code" class="p-3">
              <div class="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  class="flex min-w-0 flex-1 basis-44 items-center gap-2 text-left"
                  :aria-expanded="open === c.code"
                  :aria-controls="`rates-${c.code}`"
                  @click="open = open === c.code ? null : c.code"
                >
                  <ChevronDownIcon class="size-4 shrink-0 transition-transform" :class="open === c.code ? 'rotate-180' : ''" aria-hidden="true" />
                  <span class="font-medium">{{ c.code }}</span>
                  <span class="text-muted-foreground truncate text-sm">{{ c.name }} · {{ c.decimals }} decimal{{ c.decimals === 1 ? '' : 's' }}</span>
                </button>
                <Badge v-if="ratesOf(c.code)[0]" variant="secondary" class="tabular-nums">{{ rateText(c.code, ratesOf(c.code)[0]!.rate) }}</Badge>
                <Badge v-else variant="outline">No rate yet</Badge>
                <Button
                  variant="ghost"
                  size="sm"
                  :disabled="!!inUse.get(c.code)"
                  :title="inUse.get(c.code) ? `Used by ${inUse.get(c.code)} account(s)` : undefined"
                  @click="disable(c.code)"
                >
                  Switch off
                </Button>
              </div>

              <div v-if="open === c.code" :id="`rates-${c.code}`" class="mt-3 space-y-3">
                <form class="grid grid-cols-[1fr_1fr_auto] items-end gap-2" @submit.prevent="addRate(c.code)">
                  <div class="space-y-1">
                    <Label :for="`rate-date-${c.code}`">From date</Label>
                    <Input :id="`rate-date-${c.code}`" v-model="formFor(c.code).date" type="date" required />
                  </div>
                  <div class="space-y-1">
                    <Label :for="`rate-value-${c.code}`">₹ for 1 {{ c.code }}</Label>
                    <Input :id="`rate-value-${c.code}`" v-model="formFor(c.code).rate" inputmode="decimal" autocomplete="off" placeholder="83.20" class="tabular-nums" />
                  </div>
                  <Button type="submit" :aria-label="`Save the ${c.code} rate`"><PlusIcon aria-hidden="true" /> Save</Button>
                  <p v-if="formFor(c.code).error" class="text-destructive col-span-3 text-sm" role="alert">{{ formFor(c.code).error }}</p>
                </form>
                <p class="text-muted-foreground text-xs">A rate applies from its date until the next one. Saving a rate for a day that has one replaces it.</p>
                <ul v-if="ratesOf(c.code).length" class="max-h-64 divide-y overflow-y-auto rounded-md border text-sm" :aria-label="`${c.code} rate history`">
                  <li v-for="r in ratesOf(c.code)" :key="r.id" class="flex items-center justify-between gap-2 px-3 py-1.5">
                    <span class="tabular-nums">{{ r.date }}</span>
                    <span class="tabular-nums">{{ rateText(c.code, r.rate) }}</span>
                    <Button variant="ghost" size="icon" class="size-8" :aria-label="`Delete the rate for ${r.date}`" @click="removeRate(r)">
                      <Trash2Icon aria-hidden="true" />
                    </Button>
                  </li>
                </ul>
                <p v-else class="text-muted-foreground text-sm">No rates yet. Amounts in {{ c.code }} are left out of totals until a rate on or before their date is saved.</p>
              </div>
            </li>
          </ul>
        </template>
      </CardContent>
    </Card>

    <RateImportDialog v-model:open="importOpen" @imported="refresh" />
  </div>
</template>
