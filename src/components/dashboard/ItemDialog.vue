<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Switch } from '@/components/ui/switch'
import { MAX_NAME, kindInfo, type DashboardItem } from '@/lib/dashboards'
import { PERIODS } from '@/lib/period'
import { useDashboardsStore } from '@/stores/dashboards'
import { useLedgerStore } from '@/stores/ledger'

/** The settings of one dashboard item; with `choose`, also which dashboard to add it to. */
const props = defineProps<{ item: DashboardItem | null; choose?: boolean }>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ save: [item: DashboardItem, dashboard: string] }>()

const store = useDashboardsStore()
const ledger = useLedgerStore()
const draft = ref<DashboardItem | null>(null)
const dashboard = ref('')

watch(
  open,
  (now) => {
    if (!now || !props.item) return
    draft.value = { ...props.item }
    dashboard.value = store.active.id
  },
  { immediate: true },
)

const info = computed(() => (draft.value ? kindInfo(draft.value.kind) : null))
const accountGone = computed(() => !!draft.value?.account && !ledger.accountById.has(draft.value.account))
const full = computed(() => !!props.choose && store.isFull(dashboard.value))

function save() {
  if (!draft.value || full.value) return
  emit('save', { ...draft.value, title: draft.value.title.trim() }, dashboard.value)
  open.value = false
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="sm:max-w-sm">
      <DialogHeader>
        <DialogTitle>{{ choose ? 'Add to dashboard' : 'Item settings' }}</DialogTitle>
        <DialogDescription>{{ info?.title }}</DialogDescription>
      </DialogHeader>
      <form v-if="draft && info" id="item-form" class="space-y-4" novalidate @submit.prevent="save">
        <div v-if="choose" class="space-y-2">
          <Label for="item-dashboard">Dashboard</Label>
          <NativeSelect id="item-dashboard" v-model="dashboard">
            <NativeSelectOption v-for="d in store.dashboards" :key="d.id" :value="d.id">{{ d.name }}</NativeSelectOption>
          </NativeSelect>
          <p v-if="full" class="text-destructive text-sm" role="alert">This dashboard is full. Remove an item from it or choose another.</p>
        </div>
        <div class="space-y-2">
          <Label for="item-title">Title</Label>
          <Input id="item-title" v-model="draft.title" :maxlength="MAX_NAME" :placeholder="info.title" autocomplete="off" />
        </div>
        <div v-if="info.period" class="space-y-2">
          <Label for="item-period">Period</Label>
          <NativeSelect id="item-period" v-model="draft.period">
            <NativeSelectOption v-for="p in PERIODS" :key="p.id" :value="p.id">{{ p.label }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div v-if="info.account" class="space-y-2">
          <Label for="item-account">Accounts</Label>
          <NativeSelect id="item-account" v-model="draft.account">
            <NativeSelectOption value="">All accounts</NativeSelectOption>
            <NativeSelectOption v-if="accountGone" :value="draft.account" disabled>Deleted account</NativeSelectOption>
            <NativeSelectOption v-for="a in ledger.accounts" :key="a.id" :value="a.id">{{ a.name }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div v-if="draft.kind === 'flow'" class="flex items-center gap-2">
          <Switch id="item-detail" v-model="draft.detail" />
          <Label for="item-detail">Show categories instead of groups</Label>
        </div>
        <div class="flex items-center gap-2">
          <Switch id="item-wide" v-model="draft.wide" />
          <Label for="item-wide">Full width on tablets</Label>
        </div>
      </form>
      <DialogFooter>
        <Button variant="ghost" @click="open = false">Cancel</Button>
        <Button type="submit" form="item-form" :disabled="full">{{ choose ? 'Add' : 'Save' }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>
