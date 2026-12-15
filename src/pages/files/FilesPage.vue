<script setup lang="ts">
import {
  ArrowDownIcon,
  ArrowUpIcon,
  ChevronRightIcon,
  DownloadIcon,
  FileIcon,
  FileTextIcon,
  FolderIcon,
  FolderOpenIcon,
  FolderPlusIcon,
  PencilIcon,
  Trash2Icon,
  UploadIcon,
} from '@lucide/vue'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import SearchInput from '@/components/forms/SearchInput.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import DeviceFileBrowser from '@/components/files/DeviceFileBrowser.vue'
import { Button } from '@/components/ui/button'
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuTrigger } from '@/components/ui/context-menu'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useConfirm } from '@/composables/useConfirm'
import { usePersistentState } from '@/composables/usePersistentState'
import { ROOT_ID, type FsNode, type SortKey, childrenOf, demoFileSystem, folderSize, isFileSystem, pathOf, removeNode, sortNodes, validateName } from '@/data/files'
import { downloadText } from '@/lib/export'
import { formatBytes, formatDate } from '@/lib/format'

const MAX_UPLOAD = 256 * 1024
const confirm = useConfirm()
const { state: nodes, reset } = usePersistentState<FsNode[]>('files', { version: 1, defaults: () => demoFileSystem(), validate: (raw) => (isFileSystem(raw) ? raw : null) })

const mode = ref<'demo' | 'device'>('demo')
const cwd = ref(ROOT_ID)
const query = ref('')
const sortKey = ref<SortKey>('name')
const desc = ref(false)
const selected = ref<FsNode | null>(null)
const fileInput = ref<HTMLInputElement>()

const breadcrumb = computed(() => pathOf(nodes.value, cwd.value))
const listing = computed(() => {
  const q = query.value.trim().toLowerCase()
  // Search covers the whole tree; otherwise list the current folder.
  const base = q ? nodes.value.filter((n) => n.id !== ROOT_ID && n.name.toLowerCase().includes(q)) : childrenOf(nodes.value, cwd.value)
  return sortNodes(base, sortKey.value, desc.value)
})
const sizeOf = (n: FsNode) => (n.kind === 'folder' ? folderSize(nodes.value, n.id) : n.size)

function sortBy(key: SortKey) {
  desc.value = sortKey.value === key ? !desc.value : false
  sortKey.value = key
}

function open(node: FsNode) {
  if (node.kind === 'folder') {
    cwd.value = node.id
    query.value = ''
    selected.value = null
  } else selected.value = node
}

// Rename / new folder dialog
const nameDialog = ref<{ mode: 'rename' | 'create'; node?: FsNode; value: string } | null>(null)
const nameError = computed(() => {
  const d = nameDialog.value
  if (!d) return null
  return validateName(nodes.value, d.node?.parentId ?? cwd.value, d.value, d.node?.id)
})
function submitName() {
  const d = nameDialog.value
  if (!d || nameError.value) return
  const name = d.value.trim()
  if (d.mode === 'rename' && d.node) {
    d.node.name = name
    d.node.modified = new Date().toISOString()
  } else {
    nodes.value.push({ id: `n${Date.now().toString(36)}`, parentId: cwd.value, name, kind: 'folder', size: 0, modified: new Date().toISOString() })
  }
  toast.success(d.mode === 'rename' ? 'Renamed' : 'Folder created')
  nameDialog.value = null
}

async function remove(node: FsNode) {
  const extra = node.kind === 'folder' ? ' and everything inside it' : ''
  if (!(await confirm({ title: `Delete “${node.name}”?`, description: `This removes the item${extra} from the demo file system.`, confirmLabel: 'Delete', destructive: true, respectSkipSetting: true }))) return
  nodes.value = removeNode(nodes.value, node.id)
  if (selected.value?.id === node.id) selected.value = null
  toast.success('Deleted')
}

async function upload(files: FileList | null) {
  if (!files) return
  let added = 0
  for (const file of Array.from(files)) {
    if (file.size > MAX_UPLOAD) {
      toast.error(`${file.name} is larger than ${formatBytes(MAX_UPLOAD)} (demo limit)`)
      continue
    }
    let name = file.name
    for (let i = 1; validateName(nodes.value, cwd.value, name); i++) name = file.name.replace(/(\.[^.]*)?$/, ` (${i})$1`)
    const isText = file.type.startsWith('text/') || /\.(md|json|csv|txt|rs|ts|js)$/i.test(file.name)
    nodes.value.push({ id: `n${Date.now().toString(36)}${added}`, parentId: cwd.value, name, kind: 'file', size: file.size, modified: new Date().toISOString(), text: isText ? await file.text() : undefined })
    added++
  }
  if (added) toast.success(`Added ${added} file(s) to the demo file system`)
}

function download(node: FsNode) {
  void downloadText(node.name, node.text ?? `Demo placeholder for ${node.name} (${formatBytes(node.size)}).\n`, 'text/plain')
}

async function resetDemo() {
  if (await confirm({ title: 'Reset demo files?', confirmLabel: 'Reset' })) {
    reset()
    cwd.value = ROOT_ID
    selected.value = null
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-4 p-4 sm:p-6 lg:p-8">
    <PageHeader title="File Manager" description="A demo file system that works everywhere, plus real folders on this device in the desktop and Android app. Right-click demo items for actions." :icon="FolderOpenIcon">
      <template #actions>
        <DemoBadge />
        <Button v-if="mode === 'demo'" variant="outline" size="sm" @click="resetDemo">Reset</Button>
      </template>
    </PageHeader>

    <Tabs v-model="mode">
      <TabsList>
        <TabsTrigger value="demo">Demo file system</TabsTrigger>
        <TabsTrigger value="device">This device</TabsTrigger>
      </TabsList>
      <TabsContent value="demo" class="mt-4 space-y-4">
        <div class="flex flex-wrap items-center gap-2">
          <nav aria-label="Folder path" class="flex min-w-0 flex-1 items-center gap-1 text-sm">
            <template v-for="(crumb, i) in breadcrumb" :key="crumb.id">
              <ChevronRightIcon v-if="i" class="text-muted-foreground size-4 shrink-0" />
              <button type="button" class="hover:bg-muted truncate rounded px-1.5 py-0.5" :class="{ 'font-semibold': crumb.id === cwd }" :aria-current="crumb.id === cwd ? 'page' : undefined" @click="open(crumb)">
                {{ crumb.name }}
              </button>
            </template>
          </nav>
          <SearchInput v-model="query" class="w-full sm:w-56" placeholder="Search all files…" aria-label="Search files" />
          <Button variant="outline" size="sm" @click="nameDialog = { mode: 'create', value: 'New folder' }"><FolderPlusIcon /> New folder</Button>
          <Button size="sm" @click="fileInput?.click()"><UploadIcon /> Upload</Button>
          <input ref="fileInput" type="file" multiple class="hidden" aria-label="Upload files" @change="upload(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''" />
        </div>

        <div class="overflow-hidden rounded-xl border">
          <div class="bg-muted/50 text-muted-foreground grid grid-cols-[1fr_auto] gap-4 border-b px-3 py-2 text-xs font-medium sm:grid-cols-[1fr_7rem_10rem]">
            <button v-for="col in (['name', 'size', 'modified'] as const)" :key="col" type="button" class="hover:text-foreground flex items-center gap-1 capitalize" :class="{ 'hidden sm:flex': col === 'modified', 'justify-end sm:justify-start': col === 'size' }" @click="sortBy(col)">
              {{ col }}
              <template v-if="sortKey === col"><ArrowDownIcon v-if="desc" class="size-3" /><ArrowUpIcon v-else class="size-3" /></template>
            </button>
          </div>
          <ul role="list">
            <li v-for="node in listing" :key="node.id">
              <ContextMenu>
                <ContextMenuTrigger as-child>
                  <button
                    type="button"
                    class="hover:bg-muted/50 grid w-full grid-cols-[1fr_auto] items-center gap-4 px-3 py-2 text-left text-sm sm:grid-cols-[1fr_7rem_10rem]"
                    :class="{ 'bg-muted': selected?.id === node.id }"
                    @click="open(node)"
                  >
                    <span class="flex min-w-0 items-center gap-2">
                      <FolderIcon v-if="node.kind === 'folder'" class="text-primary size-4 shrink-0" />
                      <FileTextIcon v-else-if="node.text" class="text-muted-foreground size-4 shrink-0" />
                      <FileIcon v-else class="text-muted-foreground size-4 shrink-0" />
                      <span class="truncate">{{ node.name }}</span>
                      <span v-if="query" class="text-muted-foreground hidden truncate text-xs md:inline">— {{ pathOf(nodes, node.parentId!).map((p) => p.name).join(' / ') }}</span>
                    </span>
                    <span class="text-muted-foreground text-right text-xs tabular-nums sm:text-left">{{ formatBytes(sizeOf(node)) }}</span>
                    <span class="text-muted-foreground hidden text-xs sm:block">{{ formatDate(node.modified, { dateStyle: 'medium' }) }}</span>
                  </button>
                </ContextMenuTrigger>
                <ContextMenuContent class="w-48">
                  <ContextMenuItem @select="open(node)"><FolderOpenIcon /> Open</ContextMenuItem>
                  <ContextMenuItem v-if="node.kind === 'file'" @select="download(node)"><DownloadIcon /> Download</ContextMenuItem>
                  <ContextMenuItem @select="nameDialog = { mode: 'rename', node, value: node.name }"><PencilIcon /> Rename</ContextMenuItem>
                  <ContextMenuSeparator />
                  <ContextMenuItem variant="destructive" @select="remove(node)"><Trash2Icon /> Delete</ContextMenuItem>
                </ContextMenuContent>
              </ContextMenu>
            </li>
            <li v-if="!listing.length" class="text-muted-foreground p-8 text-center text-sm">{{ query ? `Nothing matches “${query}”.` : 'This folder is empty.' }}</li>
          </ul>
        </div>
      </TabsContent>
      <TabsContent value="device" class="mt-4">
        <DeviceFileBrowser />
      </TabsContent>
    </Tabs>

    <!-- Details / preview -->
    <Sheet :open="!!selected" @update:open="(o) => !o && (selected = null)">
      <SheetContent class="w-full sm:max-w-md">
        <SheetHeader v-if="selected">
          <SheetTitle class="truncate">{{ selected.name }}</SheetTitle>
          <SheetDescription>{{ formatBytes(selected.size) }} · modified {{ formatDate(selected.modified, { dateStyle: 'medium', timeStyle: 'short' }) }}</SheetDescription>
        </SheetHeader>
        <div v-if="selected" class="space-y-4 overflow-y-auto px-4">
          <pre v-if="selected.text !== undefined" tabindex="0" role="region" aria-label="File preview" class="bg-muted max-h-[50dvh] overflow-auto rounded-lg p-3 text-xs whitespace-pre-wrap focus-visible:ring-ring/50 outline-none focus-visible:ring-[3px]">{{ selected.text }}</pre>
          <p v-else class="text-muted-foreground rounded-lg border border-dashed p-6 text-center text-sm">No preview for this file type in demo mode.</p>
          <p class="text-muted-foreground text-xs">Location: {{ pathOf(nodes, selected.parentId!).map((p) => p.name).join(' / ') }}</p>
          <div class="flex flex-wrap gap-2">
            <Button size="sm" variant="outline" @click="download(selected)"><DownloadIcon /> Download</Button>
            <Button size="sm" variant="outline" @click="nameDialog = { mode: 'rename', node: selected, value: selected.name }"><PencilIcon /> Rename</Button>
            <Button size="sm" variant="destructive" @click="remove(selected)"><Trash2Icon /> Delete</Button>
          </div>
        </div>
      </SheetContent>
    </Sheet>

    <Dialog :open="!!nameDialog" @update:open="(o) => !o && (nameDialog = null)">
      <DialogContent class="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>{{ nameDialog?.mode === 'rename' ? 'Rename' : 'New folder' }}</DialogTitle>
          <DialogDescription>Names must be unique within a folder.</DialogDescription>
        </DialogHeader>
        <form v-if="nameDialog" class="space-y-2" @submit.prevent="submitName">
          <Input v-model="nameDialog.value" aria-label="Name" autofocus maxlength="120" :aria-invalid="!!nameError" />
          <p v-if="nameError" class="text-destructive text-sm" role="alert">{{ nameError }}</p>
          <DialogFooter class="pt-2">
            <Button type="button" variant="outline" @click="nameDialog = null">Cancel</Button>
            <Button type="submit" :disabled="!!nameError">Save</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  </div>
</template>
