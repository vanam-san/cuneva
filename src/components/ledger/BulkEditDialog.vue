<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import CategorySelect from '@/components/ledger/CategorySelect.vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type BulkUpdate, type ClearedState } from '@/services/ledger'
import { CLEARED_LABEL } from '@/services/statements'
import { useLedgerStore } from '@/stores/ledger'

/** Change category, payee, status or tags of many transactions at once. */
const props = defineProps<{ open: boolean; ids: string[] }>()
const emit = defineEmits<{ 'update:open': [open: boolean]; done: [] }>()

const ledger = useLedgerStore()
const KEEP = '__keep'
const NONE = '__none'

/** A category id, '' to keep each one, or NONE to remove them. */
const category = ref('')
const payee = ref(KEEP)
const cleared = ref<ClearedState | typeof KEEP>(KEEP)
const addTag = ref('')
const removeTag = ref('')
const saving = ref(false)
const error = ref<string | null>(null)

watch(
  () => props.open,
  (open) => {
    if (!open) return
    category.value = ''
    payee.value = KEEP
    cleared.value = KEEP
    addTag.value = ''
    removeTag.value = ''
    error.value = null
  },
)

const change = computed<BulkUpdate>(() => ({
  ids: props.ids,
  categoryId: category.value && category.value !== NONE ? category.value : null,
  clearCategory: category.value === NONE,
  payeeId: payee.value !== KEEP && payee.value !== NONE ? payee.value : null,
  clearPayee: payee.value === NONE,
  cleared: cleared.value === KEEP ? null : cleared.value,
  addTagIds: addTag.value ? [addTag.value] : [],
  removeTagIds: removeTag.value ? [removeTag.value] : [],
}))
const nothing = computed(
  () => !category.value && payee.value === KEEP && cleared.value === KEEP && !addTag.value && !removeTag.value,
)

async function apply() {
  saving.value = true
  error.value = null
  try {
    const result = await ledgerBackend().transactionBulkUpdate(change.value)
    await ledger.changed()
    toast.success(`${result.changed} transaction${result.changed === 1 ? '' : 's'} changed`, {
      description: result.skipped ? `${result.skipped} left as they were: splits and transfers keep their own categories.` : undefined,
    })
    emit('done')
    emit('update:open', false)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <Dialog :open="open" @update:open="(o) => !saving && emit('update:open', o)">
    <DialogContent class="max-h-[92dvh] overflow-y-auto sm:max-w-md">
      <DialogHeader>
        <DialogTitle>Edit {{ ids.length }} transaction{{ ids.length === 1 ? '' : 's' }}</DialogTitle>
        <DialogDescription>Only the fields you change are applied. Every change is one step: all or nothing.</DialogDescription>
      </DialogHeader>
      <form id="bulk-form" class="space-y-4" @submit.prevent="apply">
        <div class="space-y-2">
          <Label for="bulk-category">Category</Label>
          <p v-if="category === NONE" id="bulk-category" class="text-sm">
            The category will be removed.
            <Button type="button" variant="link" size="sm" class="h-auto p-0" @click="category = ''">Undo</Button>
          </p>
          <template v-else>
            <CategorySelect id="bulk-category" v-model="category" none-label="Keep as is" />
            <Button type="button" variant="link" size="sm" class="h-auto p-0" @click="category = NONE">Remove the category instead</Button>
          </template>
        </div>
        <div class="space-y-2">
          <Label for="bulk-payee">Payee</Label>
          <NativeSelect id="bulk-payee" v-model="payee" class="w-full">
            <NativeSelectOption :value="KEEP">Keep as is</NativeSelectOption>
            <NativeSelectOption :value="NONE">No payee</NativeSelectOption>
            <NativeSelectOption v-for="p in ledger.payees" :key="p.id" :value="p.id">{{ p.name }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div class="space-y-2">
          <Label for="bulk-cleared">Status</Label>
          <NativeSelect id="bulk-cleared" v-model="cleared" class="w-full">
            <NativeSelectOption :value="KEEP">Keep as is</NativeSelectOption>
            <NativeSelectOption v-for="(label, value) in CLEARED_LABEL" :key="value" :value="value">{{ label }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div v-if="ledger.tags.length" class="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div class="space-y-2">
            <Label for="bulk-add-tag">Add tag</Label>
            <NativeSelect id="bulk-add-tag" v-model="addTag" class="w-full">
              <NativeSelectOption value="">None</NativeSelectOption>
              <NativeSelectOption v-for="t in ledger.tags" :key="t.id" :value="t.id">{{ t.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div class="space-y-2">
            <Label for="bulk-remove-tag">Remove tag</Label>
            <NativeSelect id="bulk-remove-tag" v-model="removeTag" class="w-full">
              <NativeSelectOption value="">None</NativeSelectOption>
              <NativeSelectOption v-for="t in ledger.tags" :key="t.id" :value="t.id">{{ t.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
        </div>
        <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
      </form>
      <DialogFooter>
        <Button variant="ghost" :disabled="saving" @click="emit('update:open', false)">Cancel</Button>
        <Button type="submit" form="bulk-form" :disabled="saving || nothing || !ids.length">
          <Spinner v-if="saving" class="size-4" />
          Apply
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
