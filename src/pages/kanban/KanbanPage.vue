<script setup lang="ts">
import { ArrowRightLeftIcon, CalendarIcon, EllipsisIcon, GripVerticalIcon, KanbanIcon, PencilIcon, PlusIcon, Trash2Icon } from '@lucide/vue'
import { computed, reactive, ref } from 'vue'
import { VueDraggable } from 'vue-draggable-plus'
import { toast } from 'vue-sonner'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import { useConfirm } from '@/composables/useConfirm'
import { usePersistentState } from '@/composables/usePersistentState'
import { PRIORITIES, TEAM, type KanbanColumn, type KanbanTask, type Priority, demoBoard, isBoard, moveTask, removeTask, upsertTask } from '@/data/kanban'
import { formatDate } from '@/lib/format'

const confirm = useConfirm()
const { state: board, reset } = usePersistentState<KanbanColumn[]>('kanban', {
  version: 1,
  defaults: () => demoBoard(),
  validate: (raw) => (isBoard(raw) ? raw : null),
})

const PRIORITY_STYLE: Record<Priority, string> = {
  low: 'bg-muted text-muted-foreground',
  medium: 'bg-primary/10 text-primary',
  high: 'bg-warning/20 text-foreground',
  urgent: 'bg-destructive/15 text-destructive',
}
const today = new Date().toISOString().slice(0, 10)
const initials = (name: string) => name.split(' ').map((p) => p[0]).join('')

// Dialog
const open = ref(false)
const columnId = ref('backlog')
const draft = reactive<KanbanTask>({ id: '', title: '', priority: 'medium' })
const isNew = computed(() => !board.value.some((c) => c.tasks.some((t) => t.id === draft.id)))

function edit(task: Partial<KanbanTask>, column: string) {
  Object.assign(draft, { id: `t${Date.now().toString(36)}`, title: '', description: '', priority: 'medium', due: undefined, assignee: undefined }, task)
  columnId.value = column
  open.value = true
}

function save() {
  if (!draft.title.trim()) return
  const created = isNew.value
  board.value = upsertTask(board.value, columnId.value, { ...draft, title: draft.title.trim(), description: draft.description?.trim() || undefined, due: draft.due || undefined })
  open.value = false
  toast.success(created ? 'Task added' : 'Task updated')
}

async function remove(task: KanbanTask) {
  if (!(await confirm({ title: `Delete “${task.title}”?`, confirmLabel: 'Delete', destructive: true, respectSkipSetting: true }))) return
  board.value = removeTask(board.value, task.id)
  toast.success('Task deleted')
}

function moveTo(task: KanbanTask, column: string) {
  board.value = moveTask(board.value, task.id, column)
  toast(`Moved to ${board.value.find((c) => c.id === column)?.title}`)
}

async function resetDemo() {
  if (await confirm({ title: 'Reset board?', description: 'Restores the original demo tasks.', confirmLabel: 'Reset' })) reset()
}
</script>

<template>
  <div class="flex h-full w-full flex-col gap-4 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Kanban" description="Drag cards between columns, or use a card's menu to move it with the keyboard." :icon="KanbanIcon">
      <template #actions>
        <DemoBadge />
        <Button variant="outline" size="sm" @click="resetDemo">Reset</Button>
      </template>
    </PageHeader>

    <div class="-mx-4 flex snap-x snap-mandatory gap-4 overflow-x-auto px-4 pb-2 sm:mx-0 sm:px-0">
      <section
        v-for="column in board"
        :key="column.id"
        class="bg-muted/40 flex w-[85vw] max-w-80 shrink-0 snap-start flex-col rounded-xl border sm:w-72"
        :aria-label="`${column.title} column`"
      >
        <header class="flex items-center justify-between px-3 py-2.5">
          <h2 class="flex items-center gap-2 text-sm font-semibold">
            {{ column.title }} <Badge variant="secondary" class="tabular-nums">{{ column.tasks.length }}</Badge>
          </h2>
          <Button variant="ghost" size="icon-sm" :aria-label="`Add task to ${column.title}`" @click="edit({}, column.id)"><PlusIcon /></Button>
        </header>
        <div class="relative flex flex-1 flex-col">
          <!-- Empty state sits behind the list so it never becomes a draggable item. -->
          <p
            v-if="!column.tasks.length"
            class="text-muted-foreground pointer-events-none absolute inset-x-2 top-0 grid h-24 place-items-center rounded-lg border border-dashed px-3 text-center text-xs"
            data-testid="kanban-empty-column"
          >
            No tasks. Drop a card here or press + to add one.
          </p>
          <VueDraggable
            v-model="column.tasks"
            group="kanban"
            :animation="150"
            handle=".drag-handle"
            ghost-class="opacity-40"
            class="flex min-h-24 flex-1 flex-col gap-2 px-2 pb-3"
            role="list"
          >
            <article
              v-for="task in column.tasks"
              :key="task.id"
              role="listitem"
              class="bg-card group rounded-lg border p-3 shadow-xs"
            >
              <div class="flex items-start gap-1.5">
                <button type="button" class="drag-handle text-muted-foreground -ml-1 cursor-grab touch-none rounded p-0.5 active:cursor-grabbing" :aria-label="`Drag ${task.title}`">
                  <GripVerticalIcon class="size-4" />
                </button>
                <p class="min-w-0 flex-1 text-sm leading-snug font-medium">{{ task.title }}</p>
                <DropdownMenu>
                  <DropdownMenuTrigger as-child>
                    <Button variant="ghost" size="icon-xs" :aria-label="`Actions for ${task.title}`"><EllipsisIcon /></Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    <DropdownMenuItem @select="edit(task, column.id)"><PencilIcon /> Edit</DropdownMenuItem>
                    <DropdownMenuSub>
                      <DropdownMenuSubTrigger><ArrowRightLeftIcon /> Move to</DropdownMenuSubTrigger>
                      <DropdownMenuSubContent>
                        <DropdownMenuItem v-for="c in board.filter((x) => x.id !== column.id)" :key="c.id" @select="moveTo(task, c.id)">{{ c.title }}</DropdownMenuItem>
                      </DropdownMenuSubContent>
                    </DropdownMenuSub>
                    <DropdownMenuSeparator />
                    <DropdownMenuItem variant="destructive" @select="remove(task)"><Trash2Icon /> Delete</DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              </div>
              <p v-if="task.description" class="text-muted-foreground mt-1 line-clamp-2 pl-5 text-xs">{{ task.description }}</p>
              <div class="mt-2.5 flex items-center gap-2 pl-5">
                <Badge variant="outline" class="border-transparent capitalize" :class="PRIORITY_STYLE[task.priority]">{{ task.priority }}</Badge>
                <span v-if="task.due" class="flex items-center gap-1 text-xs" :class="task.due < today && column.id !== 'done' ? 'text-destructive' : 'text-muted-foreground'">
                  <CalendarIcon class="size-3" />{{ formatDate(`${task.due}T00:00:00`, { month: 'short', day: 'numeric' }) }}
                </span>
                <Avatar v-if="task.assignee" class="ml-auto size-6" :title="task.assignee">
                  <AvatarFallback class="text-[10px]">{{ initials(task.assignee) }}</AvatarFallback>
                </Avatar>
              </div>
            </article>
          </VueDraggable>
        </div>
      </section>
    </div>

    <Dialog v-model:open="open">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ isNew ? 'New task' : 'Edit task' }}</DialogTitle>
          <DialogDescription>Saved on this device (demo data).</DialogDescription>
        </DialogHeader>
        <form class="space-y-4" @submit.prevent="save">
          <div class="space-y-1.5"><Label for="task-title">Title</Label><Input id="task-title" v-model="draft.title" autofocus maxlength="80" /></div>
          <div class="space-y-1.5"><Label for="task-desc">Description</Label><Textarea id="task-desc" v-model="draft.description" maxlength="400" /></div>
          <div class="grid grid-cols-2 gap-3">
            <div class="space-y-1.5">
              <Label for="task-pri">Priority</Label>
              <Select v-model="draft.priority">
                <SelectTrigger id="task-pri" class="w-full"><SelectValue /></SelectTrigger>
                <SelectContent><SelectItem v-for="p in PRIORITIES" :key="p" :value="p" class="capitalize">{{ p }}</SelectItem></SelectContent>
              </Select>
            </div>
            <div class="space-y-1.5"><Label for="task-due">Due date</Label><Input id="task-due" v-model="draft.due" type="date" /></div>
          </div>
          <div class="space-y-1.5">
            <Label for="task-who">Assignee</Label>
            <Select :model-value="draft.assignee ?? 'none'" @update:model-value="(v) => (draft.assignee = v === 'none' ? undefined : String(v))">
              <SelectTrigger id="task-who" class="w-full"><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="none">Unassigned</SelectItem>
                <SelectItem v-for="p in TEAM" :key="p" :value="p">{{ p }}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" @click="open = false">Cancel</Button>
            <Button type="submit" :disabled="!draft.title.trim()">Save</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  </div>
</template>
