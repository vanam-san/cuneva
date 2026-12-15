<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon, ChevronRightIcon, CopyIcon, FileIcon, FolderIcon, FolderPlusIcon, RefreshCwIcon, XIcon } from '@lucide/vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import SearchInput from '@/components/forms/SearchInput.vue'
import { Button } from '@/components/ui/button'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { useNativeAction } from '@/composables/useNativeAction'
import { usePersistentState } from '@/composables/usePersistentState'
import { formatBytes, formatDate } from '@/lib/format'
import { errorMessage } from '@/services/db'
import { MAX_PREVIEW_BYTES, baseName, listDirectory, pickDirectory, readBytes, saveAs, unsupportedReason, type DirItem } from '@/services/native'

const TEXT_EXT = /\.(txt|md|json|csv|log|ts|js|rs|toml|yaml|yml|xml|html|css|vue|sql)$/i
const IMAGE_TYPES: Record<string, string> = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml', bmp: 'image/bmp' }
const MAX_ROOTS = 8

const { busy, run } = useNativeAction()
// Picked folders stay readable after a restart (persisted fs scope), so remember them.
const { state: roots } = usePersistentState<string[]>('files-device-roots', {
  version: 1,
  defaults: () => [],
  validate: (raw) => (Array.isArray(raw) && raw.every((r) => typeof r === 'string') ? raw.slice(0, MAX_ROOTS) : null),
})

const root = ref<string | null>(null)
const trail = ref<string[]>([])
const items = ref<DirItem[]>([])
const loadError = ref<string | null>(null)
const query = ref('')
const sortKey = ref<'name' | 'size' | 'modified'>('name')
const desc = ref(false)
const selected = ref<DirItem | null>(null)
const preview = ref<{ kind: 'text'; text: string } | { kind: 'image'; url: string } | { kind: 'none'; reason: string } | null>(null)

const reason = unsupportedReason('all')
const cwd = computed(() => trail.value.at(-1) ?? root.value)

const listing = computed(() => {
  const q = query.value.trim().toLowerCase()
  const list = q ? items.value.filter((i) => i.name.toLowerCase().includes(q)) : [...items.value]
  const dir = desc.value ? -1 : 1
  return list.sort((a, b) => {
    if (a.isDirectory !== b.isDirectory) return a.isDirectory ? -1 : 1
    if (sortKey.value === 'size') return ((a.size ?? 0) - (b.size ?? 0)) * dir
    if (sortKey.value === 'modified') return (a.modified ?? '').localeCompare(b.modified ?? '') * dir
    return a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' }) * dir
  })
})

async function load() {
  if (!cwd.value) return
  loadError.value = null
  try {
    items.value = await listDirectory(cwd.value)
  } catch (e) {
    items.value = []
    loadError.value = errorMessage(e)
  }
}

function openRoot(path: string) {
  root.value = path
  trail.value = []
  query.value = ''
}

async function addFolder() {
  const path = await run('Pick folder', () => pickDirectory())
  if (!path) return
  roots.value = [path, ...roots.value.filter((r) => r !== path)].slice(0, MAX_ROOTS)
  openRoot(path)
}

function forget(path: string) {
  roots.value = roots.value.filter((r) => r !== path)
  if (root.value === path) root.value = null
}

function sortBy(key: typeof sortKey.value) {
  desc.value = sortKey.value === key ? !desc.value : false
  sortKey.value = key
}

function revokePreview() {
  if (preview.value?.kind === 'image') URL.revokeObjectURL(preview.value.url)
  preview.value = null
}

async function open(item: DirItem) {
  if (item.isDirectory) {
    trail.value = [...trail.value, item.path]
    query.value = ''
    return
  }
  selected.value = item
  revokePreview()
  const ext = item.name.split('.').pop()?.toLowerCase() ?? ''
  if (item.size !== null && item.size > MAX_PREVIEW_BYTES) {
    preview.value = { kind: 'none', reason: `Files over ${formatBytes(MAX_PREVIEW_BYTES)} are not previewed.` }
    return
  }
  if (!TEXT_EXT.test(item.name) && !IMAGE_TYPES[ext]) {
    preview.value = { kind: 'none', reason: 'No preview for this file type.' }
    return
  }
  const bytes = await run('Read file', () => readBytes(item.path))
  if (!bytes) return
  preview.value = IMAGE_TYPES[ext]
    ? { kind: 'image', url: URL.createObjectURL(new Blob([bytes as Uint8Array<ArrayBuffer>], { type: IMAGE_TYPES[ext] })) }
    : { kind: 'text', text: new TextDecoder().decode(bytes.slice(0, 100_000)) }
}

async function saveCopy(item: DirItem) {
  const bytes = await run('Read file', () => readBytes(item.path))
  if (!bytes) return
  const path = await run('Save copy', () => saveAs(item.name, bytes))
  if (path) toast.success('Copy saved', { description: path })
}

watch(cwd, () => void load())
watch(selected, (s) => !s && revokePreview())
onBeforeUnmount(revokePreview)
</script>

<template>
  <div class="space-y-4">
    <p v-if="reason" role="status" class="text-muted-foreground rounded-lg border border-dashed p-6 text-center text-sm">
      Browsing real folders {{ reason }}. The demo file system in the other tab works everywhere.
    </p>

    <template v-else>
      <div class="flex flex-wrap items-center gap-2">
        <Button size="sm" :disabled="busy" @click="addFolder"><FolderPlusIcon /> Open folder…</Button>
        <template v-for="r in roots" :key="r">
          <span class="bg-muted inline-flex max-w-full items-center rounded-md text-xs" :class="{ 'ring-primary ring-1': r === root }">
            <button type="button" class="truncate px-2 py-1" :title="r" @click="openRoot(r)">{{ baseName(r) }}</button>
            <button type="button" class="hover:text-destructive px-1" :aria-label="`Forget ${baseName(r)}`" @click="forget(r)"><XIcon class="size-3" /></button>
          </span>
        </template>
      </div>
      <p v-if="!roots.length" class="text-muted-foreground text-sm">
        Open a folder to browse it. Only folders you pick are readable; they stay available after a restart until you forget them.
      </p>

      <template v-if="root">
        <div class="flex flex-wrap items-center gap-2">
          <nav aria-label="Folder path" class="flex min-w-0 flex-1 items-center gap-1 text-sm">
            <button type="button" class="hover:bg-muted truncate rounded px-1.5 py-0.5" :class="{ 'font-semibold': !trail.length }" @click="trail = []">{{ baseName(root) }}</button>
            <template v-for="(dir, i) in trail" :key="dir">
              <ChevronRightIcon class="text-muted-foreground size-4 shrink-0" />
              <button type="button" class="hover:bg-muted truncate rounded px-1.5 py-0.5" :class="{ 'font-semibold': i === trail.length - 1 }" @click="trail = trail.slice(0, i + 1)">{{ baseName(dir) }}</button>
            </template>
          </nav>
          <SearchInput v-model="query" class="w-full sm:w-56" placeholder="Filter this folder…" aria-label="Filter files" />
          <Button size="sm" variant="outline" :disabled="busy" aria-label="Reload folder" @click="load"><RefreshCwIcon /></Button>
        </div>

        <p v-if="loadError" role="alert" class="border-destructive/40 bg-destructive/5 rounded-lg border p-4 text-sm">
          <span class="font-medium">Folder unavailable.</span> It may have been moved, deleted or not be accessible.
          <span class="text-muted-foreground block text-xs">{{ loadError }}</span>
        </p>

        <div v-else class="overflow-hidden rounded-xl border">
          <div class="bg-muted/50 text-muted-foreground grid grid-cols-[1fr_auto] gap-4 border-b px-3 py-2 text-xs font-medium sm:grid-cols-[1fr_7rem_10rem]">
            <button v-for="col in (['name', 'size', 'modified'] as const)" :key="col" type="button" class="hover:text-foreground flex items-center gap-1 capitalize" :class="{ 'hidden sm:flex': col === 'modified', 'justify-end sm:justify-start': col === 'size' }" @click="sortBy(col)">
              {{ col }}
              <template v-if="sortKey === col"><ArrowDownIcon v-if="desc" class="size-3" /><ArrowUpIcon v-else class="size-3" /></template>
            </button>
          </div>
          <ul role="list" class="max-h-[60dvh] overflow-y-auto">
            <li v-for="item in listing" :key="item.path">
              <button type="button" class="hover:bg-muted/50 grid w-full grid-cols-[1fr_auto] items-center gap-4 px-3 py-2 text-left text-sm sm:grid-cols-[1fr_7rem_10rem]" @click="open(item)">
                <span class="flex min-w-0 items-center gap-2">
                  <FolderIcon v-if="item.isDirectory" class="text-primary size-4 shrink-0" />
                  <FileIcon v-else class="text-muted-foreground size-4 shrink-0" />
                  <span class="truncate">{{ item.name }}</span>
                </span>
                <span class="text-muted-foreground text-right text-xs tabular-nums sm:text-left">{{ item.size === null ? '—' : formatBytes(item.size) }}</span>
                <span class="text-muted-foreground hidden text-xs sm:block">{{ item.modified ? formatDate(item.modified, { dateStyle: 'medium' }) : '—' }}</span>
              </button>
            </li>
            <li v-if="!listing.length" class="text-muted-foreground p-8 text-center text-sm">{{ query ? `Nothing matches “${query}”.` : 'This folder is empty.' }}</li>
          </ul>
        </div>
      </template>
    </template>

    <Sheet :open="!!selected" @update:open="(o) => !o && (selected = null)">
      <SheetContent class="w-full sm:max-w-md">
        <SheetHeader v-if="selected">
          <SheetTitle class="truncate">{{ selected.name }}</SheetTitle>
          <SheetDescription>
            {{ selected.size === null ? '' : formatBytes(selected.size) }}{{ selected.modified ? ` · modified ${formatDate(selected.modified, { dateStyle: 'medium', timeStyle: 'short' })}` : '' }}
          </SheetDescription>
        </SheetHeader>
        <div v-if="selected" class="space-y-4 overflow-y-auto px-4">
          <pre v-if="preview?.kind === 'text'" tabindex="0" role="region" aria-label="File preview" class="bg-muted max-h-[50dvh] overflow-auto rounded-lg p-3 text-xs whitespace-pre-wrap focus-visible:ring-ring/50 outline-none focus-visible:ring-[3px]">{{ preview.text }}</pre>
          <img v-else-if="preview?.kind === 'image'" :src="preview.url" :alt="selected.name" class="max-h-[50dvh] w-full rounded-lg object-contain" />
          <p v-else-if="preview?.kind === 'none'" class="text-muted-foreground rounded-lg border border-dashed p-6 text-center text-sm">{{ preview.reason }}</p>
          <p class="text-muted-foreground font-mono text-xs break-all">{{ selected.path }}</p>
          <Button size="sm" variant="outline" :disabled="busy" @click="saveCopy(selected)"><CopyIcon /> Save a copy…</Button>
        </div>
      </SheetContent>
    </Sheet>
  </div>
</template>
