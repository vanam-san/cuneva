<script setup lang="ts">
import { CombineIcon, InfoIcon, PencilIcon, PlusIcon, StoreIcon, Trash2Icon, XIcon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import SearchInput from '@/components/forms/SearchInput.vue'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type Payee } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

const api = ledgerBackend()
const ledger = useLedgerStore()
const confirm = useConfirm()
const preview = api.kind === 'preview'

onMounted(() => void ledger.load(true))

const search = ref('')
const shown = computed(() => {
  const q = search.value.trim().toLowerCase()
  return q ? ledger.payees.filter((p) => p.name.toLowerCase().includes(q)) : ledger.payees
})

// ------------------------------------------------------------------------ create / edit
const editing = ref<Payee | null | undefined>(undefined)
const name = ref('')
const defaultCategory = ref('')
const saving = ref(false)
const error = ref<string | null>(null)

function edit(p: Payee | null) {
  editing.value = p
  name.value = p?.name ?? ''
  defaultCategory.value = p?.defaultCategoryId ?? ''
  error.value = null
}

async function save() {
  saving.value = true
  error.value = null
  try {
    const input = { name: name.value, defaultCategoryId: defaultCategory.value || null }
    if (editing.value) await api.payeeUpdate(editing.value.id, input)
    else await api.payeeCreate(input)
    await ledger.changed()
    editing.value = undefined
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}

async function remove(p: Payee) {
  const ok = await confirm({
    title: `Delete “${p.name}”?`,
    description: 'Transactions keep their amounts and categories but lose this payee.',
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (!ok) return
  try {
    await api.payeeDelete(p.id)
    await ledger.changed()
  } catch (e) {
    toast.error('Not deleted', { description: errorMessage(e) })
  }
}

// -------------------------------------------------------------------------------- merge
const selecting = ref(false)
const selected = ref(new Set<string>())
const mergeOpen = ref(false)
const target = ref('')
const merging = ref(false)
const mergeError = ref<string | null>(null)

function toggle(p: Payee) {
  const next = new Set(selected.value)
  if (next.has(p.id)) next.delete(p.id)
  else next.add(p.id)
  selected.value = next
}

function stopSelecting() {
  selecting.value = false
  selected.value = new Set()
}

const selectedPayees = computed(() => ledger.payees.filter((p) => selected.value.has(p.id)))

function openMerge() {
  target.value = selectedPayees.value[0]?.id ?? ''
  mergeError.value = null
  mergeOpen.value = true
}

async function merge() {
  const sources = [...selected.value].filter((id) => id !== target.value)
  if (!target.value || !sources.length) return
  merging.value = true
  mergeError.value = null
  try {
    const into = await api.payeeMerge({ targetId: target.value, sourceIds: sources })
    await ledger.changed()
    toast.success(`Merged into “${into.name}”`, { description: `${sources.length} payee${sources.length === 1 ? '' : 's'} removed; their transactions, schedules and rules now use “${into.name}”.` })
    mergeOpen.value = false
    stopSelecting()
  } catch (e) {
    mergeError.value = errorMessage(e)
  } finally {
    merging.value = false
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-4xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Payees" description="Who you pay and who pays you, with a default category each." :icon="StoreIcon">
      <template #actions>
        <Button @click="edit(null)"><PlusIcon aria-hidden="true" /> Add payee</Button>
      </template>
    </PageHeader>

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <div class="flex flex-wrap items-center gap-2">
      <div class="min-w-48 flex-1"><SearchInput v-model="search" placeholder="Search payees" aria-label="Search payees" /></div>
      <Button v-if="!selecting" variant="outline" :disabled="ledger.payees.length < 2" @click="selecting = true">
        <CombineIcon aria-hidden="true" /> Merge payees
      </Button>
    </div>

    <div v-if="selecting" class="bg-muted/50 flex flex-wrap items-center gap-2 rounded-lg border p-2" role="toolbar" aria-label="Merge payees">
      <span class="px-2 text-sm">Choose the payees that are the same: {{ selected.size }} chosen</span>
      <div class="ml-auto flex gap-2">
        <Button size="sm" :disabled="selected.size < 2" @click="openMerge"><CombineIcon aria-hidden="true" /> Merge…</Button>
        <Button size="sm" variant="ghost" aria-label="Stop merging" @click="stopSelecting"><XIcon aria-hidden="true" /></Button>
      </div>
    </div>

    <LoadErrorState v-if="ledger.error && !ledger.loaded" title="Payees could not be loaded" :message="ledger.error" @retry="ledger.load(true)" />
    <div v-else-if="!ledger.loaded" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
      <Spinner class="size-4" /> Loading payees…
    </div>
    <div v-else-if="!ledger.payees.length" class="flex flex-col items-center gap-3 rounded-lg border border-dashed px-4 py-12 text-center">
      <StoreIcon class="text-muted-foreground size-8" aria-hidden="true" />
      <p class="font-medium">No payees yet</p>
      <p class="text-muted-foreground max-w-sm text-sm">Payees are added as you record transactions, or here.</p>
    </div>
    <p v-else-if="!shown.length" class="text-muted-foreground text-sm">No payee matches “{{ search }}”.</p>
    <ul v-else class="divide-y rounded-lg border">
      <li v-for="p in shown" :key="p.id" class="flex items-center gap-3 px-3 py-2">
        <Checkbox
          v-if="selecting"
          :id="`pick-${p.id}`"
          :model-value="selected.has(p.id)"
          :aria-label="`Choose ${p.name}`"
          @update:model-value="toggle(p)"
        />
        <div class="min-w-0 flex-1">
          <p class="truncate text-sm font-medium">{{ p.name }}</p>
          <p class="text-muted-foreground truncate text-xs">
            {{ p.defaultCategoryId ? (ledger.categoryById.get(p.defaultCategoryId)?.name ?? '') : 'No default category' }}
          </p>
        </div>
        <template v-if="!selecting">
          <Button variant="ghost" size="icon" :aria-label="`Edit ${p.name}`" @click="edit(p)"><PencilIcon aria-hidden="true" /></Button>
          <Button variant="ghost" size="icon" :aria-label="`Delete ${p.name}`" @click="remove(p)"><Trash2Icon aria-hidden="true" /></Button>
        </template>
      </li>
    </ul>

    <Dialog :open="editing !== undefined" @update:open="(o) => !o && !saving && (editing = undefined)">
      <DialogContent class="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>{{ editing ? 'Edit payee' : 'Add payee' }}</DialogTitle>
          <DialogDescription>The default category is filled in when you choose this payee.</DialogDescription>
        </DialogHeader>
        <form id="payee-form" class="space-y-4" novalidate @submit.prevent="save">
          <div class="space-y-2">
            <Label for="payee-name">Name</Label>
            <Input id="payee-name" v-model="name" maxlength="200" autocomplete="off" required />
          </div>
          <div class="space-y-2">
            <Label for="payee-category">Default category</Label>
            <CategorySelect id="payee-category" v-model="defaultCategory" none-label="None (use the most frequent)" />
          </div>
          <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
        </form>
        <DialogFooter>
          <Button variant="ghost" :disabled="saving" @click="editing = undefined">Cancel</Button>
          <Button type="submit" form="payee-form" :disabled="saving || !name.trim()">
            <Spinner v-if="saving" class="size-4" />
            Save
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <Dialog v-model:open="mergeOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Merge {{ selected.size }} payees</DialogTitle>
          <DialogDescription>
            Keep one name. The others are removed and their transactions, schedules and rules move to it. This cannot be undone.
          </DialogDescription>
        </DialogHeader>
        <div class="space-y-2">
          <Label for="merge-target">Keep</Label>
          <NativeSelect id="merge-target" v-model="target" class="w-full">
            <NativeSelectOption v-for="p in selectedPayees" :key="p.id" :value="p.id">{{ p.name }}</NativeSelectOption>
          </NativeSelect>
          <p class="text-muted-foreground text-sm">
            Removed: {{ selectedPayees.filter((p) => p.id !== target).map((p) => p.name).join(', ') }}
          </p>
        </div>
        <p v-if="mergeError" class="text-destructive text-sm" role="alert">{{ mergeError }}</p>
        <DialogFooter>
          <Button variant="ghost" :disabled="merging" @click="mergeOpen = false">Cancel</Button>
          <Button :disabled="merging || !target" @click="merge">
            <Spinner v-if="merging" class="size-4" />
            Merge
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
