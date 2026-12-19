<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon, HistoryIcon, InfoIcon, PencilIcon, PlusIcon, Trash2Icon, WandSparklesIcon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import RuleApplyDialog from '@/components/planning/RuleApplyDialog.vue'
import RuleEditor from '@/components/planning/RuleEditor.vue'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { useConfirm } from '@/composables/useConfirm'
import { describeRule, type RuleNames } from '@/lib/rules'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type Rule } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'

const api = ledgerBackend()
const ledger = useLedgerStore()
const confirm = useConfirm()
const preview = api.kind === 'preview'

const rules = ref<Rule[]>([])
const loaded = ref(false)
const loadError = ref<string | null>(null)
const busy = ref(false)

async function load() {
  loadError.value = null
  try {
    await ledger.load()
    rules.value = await api.ruleList()
    loaded.value = true
  } catch (e) {
    loadError.value = errorMessage(e)
  }
}

onMounted(load)

const names = computed<RuleNames>(() => ({
  payee: (id) => ledger.payeeById.get(id)?.name,
  category: (id) => ledger.categoryById.get(id)?.name,
  tag: (id) => ledger.tagById.get(id)?.name,
  account: (id) => ledger.accountById.get(id)?.name,
  money: (minor) => formatMoney(minor, ledger.baseCurrency, ledger.decimals(ledger.baseCurrency)),
}))

const editorOpen = ref(false)
const editing = ref<Rule | null>(null)
const applyOpen = ref(false)
const applying = ref<Rule | null>(null)

function edit(rule: Rule | null) {
  editing.value = rule
  editorOpen.value = true
}

function applyPast(rule: Rule) {
  applying.value = rule
  applyOpen.value = true
}

async function saved(rule: Rule) {
  await load()
  const isNew = editing.value === null
  if (isNew) {
    toast.success(`Rule “${rule.name}” added`, {
      description: 'It runs on new and imported transactions from now on.',
      action: { label: 'Apply to past', onClick: () => applyPast(rule) },
    })
  }
}

async function setEnabled(rule: Rule, enabled: boolean) {
  busy.value = true
  try {
    await api.ruleUpdate(rule.id, { name: rule.name, enabled, matchMode: rule.matchMode, conditions: rule.conditions, actions: rule.actions })
    await load()
  } catch (e) {
    toast.error('Not changed', { description: errorMessage(e) })
  } finally {
    busy.value = false
  }
}

async function move(index: number, by: -1 | 1) {
  const order = rules.value.map((r) => r.id)
  const target = index + by
  if (target < 0 || target >= order.length) return
  ;[order[index], order[target]] = [order[target]!, order[index]!]
  busy.value = true
  try {
    rules.value = await api.ruleReorder(order)
  } catch (e) {
    toast.error('Not moved', { description: errorMessage(e) })
  } finally {
    busy.value = false
  }
}

async function remove(rule: Rule) {
  const ok = await confirm({
    title: `Delete rule “${rule.name}”?`,
    description: 'Transactions it already changed keep their payee, category and tags.',
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (!ok) return
  try {
    await api.ruleDelete(rule.id)
    await load()
  } catch (e) {
    toast.error('Not deleted', { description: errorMessage(e) })
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-4xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Rules" description="Fill in the payee, category and tags of new and imported transactions." :icon="WandSparklesIcon">
      <template #actions>
        <Button @click="edit(null)"><PlusIcon aria-hidden="true" /> Add rule</Button>
      </template>
    </PageHeader>

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <LoadErrorState v-if="loadError" title="Rules could not be loaded" :message="loadError" @retry="load" />
    <div v-else-if="!loaded" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
      <Spinner class="size-4" /> Loading rules…
    </div>
    <div v-else-if="!rules.length" class="flex flex-col items-center gap-3 rounded-lg border border-dashed px-4 py-12 text-center">
      <WandSparklesIcon class="text-muted-foreground size-8" aria-hidden="true" />
      <p class="font-medium">No rules yet</p>
      <p class="text-muted-foreground max-w-sm text-sm">
        A rule such as “payee contains swiggy → Food” fills in the category for you, by hand and on import.
      </p>
      <Button variant="outline" @click="edit(null)"><PlusIcon aria-hidden="true" /> Add rule</Button>
    </div>
    <template v-else>
      <p class="text-muted-foreground text-sm">
        Rules run from the top. The first rule that sets a payee wins, then the first that sets a category; tags from every matching rule are added.
        Rules never overwrite what you chose.
      </p>
      <ol class="divide-y rounded-lg border" aria-label="Rules, in the order they run">
        <li v-for="(rule, i) in rules" :key="rule.id" class="flex flex-wrap items-center gap-x-3 gap-y-2 px-3 py-3" :class="{ 'opacity-60': !rule.enabled }">
          <span class="text-muted-foreground w-5 text-right text-sm tabular-nums" aria-hidden="true">{{ i + 1 }}</span>
          <div class="min-w-0 flex-1 basis-48">
            <p class="flex items-center gap-2 text-sm font-medium">
              {{ rule.name }}
              <Badge v-if="!rule.enabled" variant="outline">Off</Badge>
            </p>
            <p class="text-muted-foreground text-xs break-words">{{ describeRule(rule, names) }}</p>
          </div>
          <div class="flex items-center gap-1">
            <Switch :model-value="rule.enabled" :disabled="busy" :aria-label="`Rule ${rule.name} on`" @update:model-value="(v) => setEnabled(rule, v)" />
            <Button variant="ghost" size="icon" :disabled="busy || i === 0" :aria-label="`Move ${rule.name} up`" @click="move(i, -1)"><ArrowUpIcon aria-hidden="true" /></Button>
            <Button variant="ghost" size="icon" :disabled="busy || i === rules.length - 1" :aria-label="`Move ${rule.name} down`" @click="move(i, 1)">
              <ArrowDownIcon aria-hidden="true" />
            </Button>
            <Button variant="ghost" size="icon" :aria-label="`Apply ${rule.name} to past transactions`" @click="applyPast(rule)"><HistoryIcon aria-hidden="true" /></Button>
            <Button variant="ghost" size="icon" :aria-label="`Edit ${rule.name}`" @click="edit(rule)"><PencilIcon aria-hidden="true" /></Button>
            <Button variant="ghost" size="icon" :aria-label="`Delete ${rule.name}`" @click="remove(rule)"><Trash2Icon aria-hidden="true" /></Button>
          </div>
        </li>
      </ol>
    </template>

    <RuleEditor v-model:open="editorOpen" :rule="editing" @saved="saved" />
    <RuleApplyDialog v-model:open="applyOpen" :rule="applying" @applied="load" />
  </div>
</template>
