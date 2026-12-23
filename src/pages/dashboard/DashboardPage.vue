<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon, CheckIcon, CopyIcon, EllipsisVerticalIcon, LayoutDashboardIcon, PencilIcon, PlusIcon, RotateCcwIcon, SquarePenIcon, Trash2Icon } from '@lucide/vue'
import { computed, ref } from 'vue'
import AddItemSheet from '@/components/dashboard/AddItemSheet.vue'
import DashboardBoard from '@/components/dashboard/DashboardBoard.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { useConfirm } from '@/composables/useConfirm'
import { MAX_DASHBOARDS, MAX_NAME } from '@/lib/dashboards'
import { useDashboardsStore } from '@/stores/dashboards'

/** The user's dashboards: pick one, change what it shows, or make another. */
const store = useDashboardsStore()
const confirm = useConfirm()

const editing = ref(false)
const adding = ref(false)
const current = computed(() => store.active)
const position = computed(() => store.dashboards.findIndex((d) => d.id === current.value.id))

const naming = ref<'new' | 'rename' | null>(null)
const name = ref('')
function askName(kind: 'new' | 'rename') {
  name.value = kind === 'rename' ? current.value.name : ''
  naming.value = kind
}
function saveName() {
  if (!name.value.trim()) return
  if (naming.value === 'rename') store.rename(current.value.id, name.value)
  else if (store.create(name.value)) editing.value = true
  naming.value = null
}

async function reset() {
  const { id, name: title } = current.value
  const ok = await confirm({
    title: `Reset “${title}”?`,
    description: 'Its items are replaced with the ones Cuneva starts with. Your transactions are not touched.',
    confirmLabel: 'Reset',
    destructive: true,
  })
  if (ok) store.reset(id)
}

async function remove() {
  const { id, name: title } = current.value
  const ok = await confirm({
    title: `Delete “${title}”?`,
    description: 'Only the dashboard is deleted. Your transactions are not touched.',
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (ok) store.remove(id)
}
</script>

<template>
  <div class="w-full space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Dashboard" description="The figures and charts you want to see first." :icon="LayoutDashboardIcon" />

    <div class="flex items-center gap-2">
      <NativeSelect :model-value="current.id" class="min-w-0 flex-1 sm:max-w-64" aria-label="Dashboard shown" @update:model-value="(id) => store.select(String(id))">
        <NativeSelectOption v-for="d in store.dashboards" :key="d.id" :value="d.id">{{ d.name }}</NativeSelectOption>
      </NativeSelect>
      <Button v-if="editing" variant="outline" @click="adding = true"><PlusIcon aria-hidden="true" /> Add</Button>
      <Button :variant="editing ? 'default' : 'outline'" @click="editing = !editing">
        <component :is="editing ? CheckIcon : SquarePenIcon" aria-hidden="true" /> {{ editing ? 'Done' : 'Edit' }}
      </Button>
      <DropdownMenu>
        <DropdownMenuTrigger as-child>
          <Button variant="outline" size="icon" aria-label="Manage dashboards"><EllipsisVerticalIcon /></Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="w-56">
          <DropdownMenuItem :disabled="!store.canAddDashboard" @select="askName('new')"><PlusIcon /> New dashboard</DropdownMenuItem>
          <DropdownMenuItem :disabled="!store.canAddDashboard" @select="store.duplicate(current.id)"><CopyIcon /> Duplicate</DropdownMenuItem>
          <p v-if="!store.canAddDashboard" class="text-muted-foreground px-2 py-1 text-xs">You have the most dashboards allowed ({{ MAX_DASHBOARDS }}).</p>
          <DropdownMenuItem @select="askName('rename')"><PencilIcon /> Rename</DropdownMenuItem>
          <DropdownMenuItem :disabled="position === 0" @select="store.move(current.id, -1)"><ArrowUpIcon /> Move earlier</DropdownMenuItem>
          <DropdownMenuItem :disabled="position === store.dashboards.length - 1" @select="store.move(current.id, 1)"><ArrowDownIcon /> Move later</DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem @select="reset"><RotateCcwIcon /> Reset to default</DropdownMenuItem>
          <DropdownMenuItem variant="destructive" :disabled="store.dashboards.length === 1" @select="remove"><Trash2Icon /> Delete</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
    </div>

    <DashboardBoard v-if="current.items.length" :key="current.id" :dashboard="current" :editing="editing" />
    <div v-else class="space-y-3 rounded-xl border border-dashed px-4 py-16 text-center">
      <p class="font-medium">This dashboard is empty</p>
      <p class="text-muted-foreground text-sm">Add figures and charts to it, as many times as you like.</p>
      <Button @click="((editing = true), (adding = true))"><PlusIcon aria-hidden="true" /> Add the first item</Button>
    </div>

    <AddItemSheet v-model:open="adding" />

    <Dialog :open="naming !== null" @update:open="(o) => !o && (naming = null)">
      <DialogContent class="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>{{ naming === 'rename' ? 'Rename dashboard' : 'New dashboard' }}</DialogTitle>
          <DialogDescription>{{ naming === 'rename' ? 'Its items stay as they are.' : 'It starts empty; add what you want to see.' }}</DialogDescription>
        </DialogHeader>
        <form id="dashboard-form" class="space-y-2" novalidate @submit.prevent="saveName">
          <Label for="dashboard-name">Name</Label>
          <Input id="dashboard-name" v-model="name" :maxlength="MAX_NAME" autocomplete="off" required />
        </form>
        <DialogFooter>
          <Button variant="ghost" @click="naming = null">Cancel</Button>
          <Button type="submit" form="dashboard-form" :disabled="!name.trim()">{{ naming === 'rename' ? 'Rename' : 'Create' }}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
