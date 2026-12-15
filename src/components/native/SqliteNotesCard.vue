<script setup lang="ts">
import { DatabaseIcon, PencilIcon, PinIcon, PinOffIcon, PlusIcon, Trash2Icon } from '@lucide/vue'
import { watchDebounced } from '@vueuse/core'
import { onMounted, reactive, ref } from 'vue'
import { toast } from 'vue-sonner'
import SearchInput from '@/components/forms/SearchInput.vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { useConfirm } from '@/composables/useConfirm'
import { useNativeAction } from '@/composables/useNativeAction'
import { formatDate } from '@/lib/format'
import { db, type Activity, type Note } from '@/services/db'
import { isSupported } from '@/services/native'
import NativeCard from './NativeCard.vue'

const { busy, run } = useNativeAction()
const confirm = useConfirm()
const notes = ref<Note[]>([])
const activity = ref<Activity[]>([])
const query = ref('')
const editing = ref<number | null>(null)
const draft = reactive({ title: '', body: '', pinned: false })
const titleError = ref<string | null>(null)

async function load() {
  await run('Load notes', async () => {
    const [n, a] = await Promise.all([db.notesList(query.value), db.activityList(8)])
    notes.value = n
    activity.value = a
  })
}

function startEdit(note?: Note) {
  editing.value = note?.id ?? 0
  Object.assign(draft, note ? { title: note.title, body: note.body, pinned: note.pinned } : { title: '', body: '', pinned: false })
  titleError.value = null
}

async function submit() {
  const title = draft.title.trim()
  titleError.value = !title ? 'Title is required.' : title.length > 200 ? 'Title must be 200 characters or fewer.' : null
  if (titleError.value) return
  const id = editing.value
  const saved = await run('Save note', () => (id ? db.noteUpdate(id, { ...draft, title }) : db.noteCreate({ ...draft, title })))
  if (!saved) return
  toast.success(id ? 'Note updated' : 'Note created')
  editing.value = null
  await load()
}

async function togglePin(note: Note) {
  if (await run('Pin note', () => db.noteUpdate(note.id, { title: note.title, body: note.body, pinned: !note.pinned }))) await load()
}

async function remove(note: Note) {
  if (!(await confirm({ title: `Delete “${note.title}”?`, description: 'The row is removed from SQLite.', confirmLabel: 'Delete', destructive: true, respectSkipSetting: true }))) return
  await run('Delete note', () => db.noteDelete(note.id))
  toast.success('Note deleted')
  await load()
}

watchDebounced(query, () => void load(), { debounce: 250 })
onMounted(() => {
  if (isSupported('all')) void load()
})
</script>

<template>
  <NativeCard title="SQLite CRUD" description="Notes stored in a local SQLite table through parameterized Rust commands." :icon="DatabaseIcon" support="all" class="lg:col-span-2">
    <div class="flex flex-wrap gap-2">
      <SearchInput v-model="query" class="min-w-0 flex-1" placeholder="Search notes…" aria-label="Search notes" />
      <Button size="sm" :disabled="busy" @click="startEdit()"><PlusIcon /> New note</Button>
    </div>

    <form v-if="editing !== null" class="bg-muted/40 space-y-2 rounded-lg border p-3" @submit.prevent="submit">
      <div class="space-y-1">
        <Label for="note-title">Title</Label>
        <Input id="note-title" v-model="draft.title" maxlength="200" autofocus :aria-invalid="!!titleError" aria-describedby="note-title-error" />
        <p v-if="titleError" id="note-title-error" class="text-destructive text-xs" role="alert">{{ titleError }}</p>
      </div>
      <div class="space-y-1">
        <Label for="note-body">Body</Label>
        <Textarea id="note-body" v-model="draft.body" rows="3" />
      </div>
      <label class="flex items-center gap-2 text-sm"><input v-model="draft.pinned" type="checkbox" class="accent-primary size-4" /> Pinned</label>
      <div class="flex gap-2">
        <Button size="sm" type="submit" :disabled="busy">{{ editing ? 'Save changes' : 'Create' }}</Button>
        <Button size="sm" type="button" variant="outline" @click="editing = null">Cancel</Button>
      </div>
    </form>

    <ul class="divide-y rounded-lg border" aria-label="Notes">
      <li v-for="note in notes" :key="note.id" class="flex items-start gap-3 p-3">
        <div class="min-w-0 flex-1">
          <p class="flex items-center gap-1.5 text-sm font-medium">
            <PinIcon v-if="note.pinned" class="text-primary size-3.5 shrink-0" aria-label="Pinned" />
            <span class="truncate">{{ note.title }}</span>
          </p>
          <p v-if="note.body" class="text-muted-foreground line-clamp-2 text-xs">{{ note.body }}</p>
          <p class="text-muted-foreground mt-1 text-[11px]">#{{ note.id }} · updated {{ formatDate(note.updatedAt, { dateStyle: 'medium', timeStyle: 'short' }) }}</p>
        </div>
        <div class="flex shrink-0 gap-1">
          <Button size="icon-sm" variant="ghost" :aria-label="note.pinned ? `Unpin ${note.title}` : `Pin ${note.title}`" @click="togglePin(note)">
            <PinOffIcon v-if="note.pinned" /><PinIcon v-else />
          </Button>
          <Button size="icon-sm" variant="ghost" :aria-label="`Edit ${note.title}`" @click="startEdit(note)"><PencilIcon /></Button>
          <Button size="icon-sm" variant="ghost" :aria-label="`Delete ${note.title}`" @click="remove(note)"><Trash2Icon /></Button>
        </div>
      </li>
      <li v-if="!notes.length" class="text-muted-foreground p-6 text-center text-sm">{{ query ? `No notes match “${query}”.` : 'No notes yet.' }}</li>
    </ul>

    <div>
      <h3 class="mb-1 text-sm font-medium">Recent activity</h3>
      <ol class="text-muted-foreground space-y-0.5 text-xs">
        <li v-for="a in activity" :key="a.id"><span class="font-mono">{{ formatDate(a.createdAt, { timeStyle: 'medium' }) }}</span> · {{ a.kind }} · {{ a.message }}</li>
      </ol>
    </div>
  </NativeCard>
</template>
