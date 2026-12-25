<script setup lang="ts">
import { EyeIcon, EyeOffIcon, HashIcon, InfoIcon, PencilIcon, PlusIcon, TagsIcon, Trash2Icon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type Category, type CategoryGroup, type CategoryKind, type Tag } from '@/services/ledger'
import { useLedgerStore } from '@/stores/ledger'

const api = ledgerBackend()
const ledger = useLedgerStore()
const confirm = useConfirm()
const preview = api.kind === 'preview'

onMounted(() => void ledger.load(true))

const byKind = computed(() =>
  (['expense', 'income'] as CategoryKind[]).map((kind) => ({
    kind,
    title: kind === 'expense' ? 'Expense categories' : 'Income categories',
    groups: ledger.groups.filter((g) => g.kind === kind),
  })),
)

// One dialog for every name edit: group, category or tag, new or renamed.
type Editing =
  | { what: 'group'; group: CategoryGroup | null; kind: CategoryKind }
  | { what: 'category'; category: Category | null; groupId: string }
  | { what: 'tag'; tag: Tag | null }

const editing = ref<Editing | null>(null)
const name = ref('')
const groupId = ref('')
const kind = ref<CategoryKind>('expense')
const color = ref('')
const saving = ref(false)
const error = ref<string | null>(null)

function open(e: Editing) {
  editing.value = e
  error.value = null
  if (e.what === 'group') {
    name.value = e.group?.name ?? ''
    kind.value = e.group?.kind ?? e.kind
  } else if (e.what === 'category') {
    name.value = e.category?.name ?? ''
    groupId.value = e.category?.groupId ?? e.groupId
  } else {
    name.value = e.tag?.name ?? ''
    color.value = e.tag?.color ?? ''
  }
}

const dialogTitle = computed(() => {
  const e = editing.value
  if (!e) return ''
  const noun = e.what === 'group' ? 'group' : e.what
  const existing = e.what === 'group' ? e.group : e.what === 'category' ? e.category : e.tag
  return existing ? `Rename ${noun}` : `Add ${noun}`
})

async function save() {
  const e = editing.value
  if (!e) return
  saving.value = true
  error.value = null
  try {
    if (e.what === 'group') {
      const input = { name: name.value, kind: kind.value, hidden: e.group?.hidden ?? false, sortOrder: e.group?.sortOrder ?? ledger.groups.length }
      if (e.group) await api.categoryGroupUpdate(e.group.id, input)
      else await api.categoryGroupCreate(input)
    } else if (e.what === 'category') {
      const siblings = ledger.groups.find((g) => g.id === groupId.value)?.categories.length ?? 0
      const input = { groupId: groupId.value, name: name.value, hidden: e.category?.hidden ?? false, sortOrder: e.category?.sortOrder ?? siblings }
      if (e.category) await api.categoryUpdate(e.category.id, input)
      else await api.categoryCreate(input)
    } else {
      const input = { name: name.value, color: color.value || null }
      if (e.tag) await api.tagUpdate(e.tag.id, input)
      else await api.tagCreate(input)
    }
    await ledger.changed()
    editing.value = null
  } catch (err) {
    error.value = errorMessage(err)
  } finally {
    saving.value = false
  }
}

async function run(action: () => Promise<unknown>, done?: string) {
  try {
    await action()
    await ledger.changed()
    if (done) toast.success(done)
  } catch (e) {
    toast.error('Not changed', { description: errorMessage(e) })
  }
}

const toggleGroup = (g: CategoryGroup) =>
  run(() => api.categoryGroupUpdate(g.id, { name: g.name, kind: g.kind, hidden: !g.hidden, sortOrder: g.sortOrder }))
const toggleCategory = (c: Category) =>
  run(() => api.categoryUpdate(c.id, { groupId: c.groupId, name: c.name, hidden: !c.hidden, sortOrder: c.sortOrder }))

async function removeGroup(g: CategoryGroup) {
  if (await confirm({ title: `Delete the group “${g.name}”?`, description: 'Only an empty group can be deleted.', confirmLabel: 'Delete', destructive: true, respectSkipSetting: true }))
    await run(() => api.categoryGroupDelete(g.id), 'Group deleted')
}
async function removeCategory(c: Category) {
  if (await confirm({ title: `Delete “${c.name}”?`, description: 'A category that transactions use cannot be deleted; hide it instead.', confirmLabel: 'Delete', destructive: true, respectSkipSetting: true }))
    await run(() => api.categoryDelete(c.id), 'Category deleted')
}
async function removeTag(t: Tag) {
  if (await confirm({ title: `Delete the tag “${t.name}”?`, description: 'It is removed from every transaction.', confirmLabel: 'Delete', destructive: true, respectSkipSetting: true }))
    await run(() => api.tagDelete(t.id), 'Tag deleted')
}
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-8 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Categories" description="Grouped expense and income categories, and free tags." :icon="TagsIcon" />

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <LoadErrorState v-if="ledger.error && !ledger.loaded" title="Categories could not be loaded" :message="ledger.error" @retry="ledger.load(true)" />
    <div v-else-if="!ledger.loaded" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
      <Spinner class="size-4" /> Loading categories…
    </div>

    <template v-else>
      <section v-for="section in byKind" :key="section.kind" class="space-y-3" :aria-label="section.title">
        <div class="flex items-center justify-between gap-2">
          <h2 class="text-lg font-semibold">{{ section.title }}</h2>
          <Button variant="outline" size="sm" @click="open({ what: 'group', group: null, kind: section.kind })">
            <PlusIcon aria-hidden="true" /> Add group
          </Button>
        </div>
        <div class="grid grid-cols-1 gap-4 md:grid-cols-2">
          <Card v-for="g in section.groups" :key="g.id" :class="g.hidden ? 'opacity-70' : ''">
            <CardHeader class="flex flex-row items-center justify-between gap-2 space-y-0 pb-2">
              <CardTitle class="flex min-w-0 items-center gap-2 text-base">
                <span class="truncate py-0.5" :title="g.name">{{ g.name }}</span>
                <Badge v-if="g.hidden" variant="outline">Hidden</Badge>
              </CardTitle>
              <div class="flex shrink-0">
                <Button variant="ghost" size="icon" :aria-label="`Rename ${g.name}`" @click="open({ what: 'group', group: g, kind: g.kind })">
                  <PencilIcon aria-hidden="true" />
                </Button>
                <Button variant="ghost" size="icon" :aria-label="g.hidden ? `Show ${g.name}` : `Hide ${g.name}`" @click="toggleGroup(g)">
                  <EyeIcon v-if="g.hidden" aria-hidden="true" />
                  <EyeOffIcon v-else aria-hidden="true" />
                </Button>
                <Button v-if="!g.categories.length" variant="ghost" size="icon" :aria-label="`Delete ${g.name}`" @click="removeGroup(g)">
                  <Trash2Icon aria-hidden="true" />
                </Button>
              </div>
            </CardHeader>
            <CardContent class="space-y-1">
              <ul class="divide-y">
                <li v-for="c in g.categories" :key="c.id" class="flex items-center gap-2 py-1.5">
                  <span class="min-w-0 flex-1 truncate text-sm" :class="c.hidden ? 'text-muted-foreground line-through' : ''">{{ c.name }}</span>
                  <Button variant="ghost" size="icon" class="size-8" :aria-label="`Rename or move ${c.name}`" @click="open({ what: 'category', category: c, groupId: g.id })">
                    <PencilIcon class="size-4" aria-hidden="true" />
                  </Button>
                  <Button variant="ghost" size="icon" class="size-8" :aria-label="c.hidden ? `Show ${c.name}` : `Hide ${c.name}`" @click="toggleCategory(c)">
                    <EyeIcon v-if="c.hidden" class="size-4" aria-hidden="true" />
                    <EyeOffIcon v-else class="size-4" aria-hidden="true" />
                  </Button>
                  <Button variant="ghost" size="icon" class="size-8" :aria-label="`Delete ${c.name}`" @click="removeCategory(c)">
                    <Trash2Icon class="size-4" aria-hidden="true" />
                  </Button>
                </li>
              </ul>
              <Button variant="ghost" size="sm" @click="open({ what: 'category', category: null, groupId: g.id })">
                <PlusIcon aria-hidden="true" /> Add category
              </Button>
            </CardContent>
          </Card>
        </div>
      </section>

      <section class="space-y-3" aria-labelledby="tags-title">
        <div class="flex items-center justify-between gap-2">
          <div>
            <h2 id="tags-title" class="text-lg font-semibold">Tags</h2>
            <p class="text-muted-foreground text-sm">Free labels across categories, such as a trip or a project.</p>
          </div>
          <Button variant="outline" size="sm" @click="open({ what: 'tag', tag: null })"><PlusIcon aria-hidden="true" /> Add tag</Button>
        </div>
        <p v-if="!ledger.tags.length" class="text-muted-foreground text-sm">No tags yet.</p>
        <ul v-else class="flex flex-wrap gap-2">
          <li v-for="t in ledger.tags" :key="t.id" class="flex items-center gap-1 rounded-full border py-1 pr-1 pl-3 text-sm">
            <span v-if="t.color" class="size-2.5 rounded-full" :style="{ background: t.color }" aria-hidden="true" />
            <HashIcon v-else class="text-muted-foreground size-3.5" aria-hidden="true" />
            {{ t.name }}
            <Button variant="ghost" size="icon" class="size-7" :aria-label="`Rename ${t.name}`" @click="open({ what: 'tag', tag: t })">
              <PencilIcon class="size-3.5" aria-hidden="true" />
            </Button>
            <Button variant="ghost" size="icon" class="size-7" :aria-label="`Delete ${t.name}`" @click="removeTag(t)">
              <Trash2Icon class="size-3.5" aria-hidden="true" />
            </Button>
          </li>
        </ul>
      </section>
    </template>

    <Dialog :open="editing !== null" @update:open="(o) => !o && !saving && (editing = null)">
      <DialogContent class="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>{{ dialogTitle }}</DialogTitle>
          <DialogDescription class="sr-only">Name</DialogDescription>
        </DialogHeader>
        <form id="name-form" class="space-y-4" novalidate @submit.prevent="save">
          <div class="space-y-2">
            <Label for="name-input">Name</Label>
            <Input id="name-input" v-model="name" maxlength="100" autocomplete="off" required />
          </div>
          <div v-if="editing?.what === 'group' && !editing.group" class="space-y-2">
            <Label for="kind-input">Kind</Label>
            <NativeSelect id="kind-input" v-model="kind" class="w-full">
              <NativeSelectOption value="expense">Expense</NativeSelectOption>
              <NativeSelectOption value="income">Income</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="editing?.what === 'category'" class="space-y-2">
            <Label for="group-input">Group</Label>
            <NativeSelect id="group-input" v-model="groupId" class="w-full">
              <NativeSelectOption v-for="g in ledger.groups" :key="g.id" :value="g.id">{{ g.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
          <div v-if="editing?.what === 'tag'" class="space-y-2">
            <Label for="color-input">Colour (optional)</Label>
            <div class="flex items-center gap-2">
              <input id="color-input" v-model="color" type="color" class="h-9 w-12 rounded border" />
              <Button v-if="color" type="button" variant="ghost" size="sm" @click="color = ''">No colour</Button>
            </div>
          </div>
          <p v-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
        </form>
        <DialogFooter>
          <Button variant="ghost" :disabled="saving" @click="editing = null">Cancel</Button>
          <Button type="submit" form="name-form" :disabled="saving || !name.trim()">
            <Spinner v-if="saving" class="size-4" />
            Save
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
