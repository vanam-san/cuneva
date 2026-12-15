<script setup lang="ts">
import { ChevronLeftIcon, ChevronRightIcon, DownloadIcon, Grid3x3Icon, ImagesIcon, ListIcon, PlayIcon } from '@lucide/vue'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import SearchInput from '@/components/forms/SearchInput.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { MEDIA_TAGS, type MediaTag, demoMedia } from '@/data/media'
import { downloadDataUrl } from '@/lib/export'
import { formatBytes, formatDate } from '@/lib/format'

const items = demoMedia()
const layout = ref<'grid' | 'list'>('grid')
const tag = ref<MediaTag | 'all'>('all')
const kind = ref<'all' | 'image' | 'video'>('all')
const query = ref('')

const filtered = computed(() =>
  items.filter(
    (m) =>
      (tag.value === 'all' || m.tag === tag.value) &&
      (kind.value === 'all' || m.kind === kind.value) &&
      (!query.value || m.title.toLowerCase().includes(query.value.toLowerCase())),
  ),
)

const index = ref<number | null>(null)
const current = computed(() => (index.value === null ? undefined : filtered.value[index.value]))
const lightboxOpen = computed({ get: () => index.value !== null, set: (v) => !v && (index.value = null) })
function step(delta: number) {
  if (index.value === null) return
  index.value = (index.value + delta + filtered.value.length) % filtered.value.length
}
function onKey(e: KeyboardEvent) {
  if (e.key === 'ArrowRight') step(1)
  if (e.key === 'ArrowLeft') step(-1)
}
async function download() {
  if (!current.value || current.value.kind === 'video') return
  if (!(await downloadDataUrl(`${current.value.title.toLowerCase().replace(/\s+/g, '-')}.svg`, current.value.src))) return
  toast.success('Image exported')
}
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-4 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Media Gallery" description="Filterable gallery with grid and list layouts and a keyboard-friendly lightbox." :icon="ImagesIcon">
      <template #actions><DemoBadge /></template>
    </PageHeader>

    <div class="flex flex-wrap items-center gap-2">
      <SearchInput v-model="query" class="w-full sm:w-56" placeholder="Search media…" aria-label="Search media" />
      <ToggleGroup v-model="tag" type="single" variant="outline" size="sm" aria-label="Filter by tag" class="flex-wrap">
        <ToggleGroupItem value="all">All</ToggleGroupItem>
        <ToggleGroupItem v-for="t in MEDIA_TAGS" :key="t" :value="t" class="capitalize">{{ t }}</ToggleGroupItem>
      </ToggleGroup>
      <ToggleGroup v-model="kind" type="single" variant="outline" size="sm" aria-label="Filter by type">
        <ToggleGroupItem value="all">Any</ToggleGroupItem>
        <ToggleGroupItem value="image">Images</ToggleGroupItem>
        <ToggleGroupItem value="video">Videos</ToggleGroupItem>
      </ToggleGroup>
      <ToggleGroup v-model="layout" type="single" variant="outline" size="sm" class="ml-auto" aria-label="Layout">
        <ToggleGroupItem value="grid" aria-label="Grid layout"><Grid3x3Icon /></ToggleGroupItem>
        <ToggleGroupItem value="list" aria-label="List layout"><ListIcon /></ToggleGroupItem>
      </ToggleGroup>
    </div>

    <Empty v-if="!filtered.length" class="border">
      <EmptyHeader><EmptyTitle>No media found</EmptyTitle><EmptyDescription>Try another filter or search term.</EmptyDescription></EmptyHeader>
    </Empty>

    <ul v-else-if="layout === 'grid'" class="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
      <li v-for="(m, i) in filtered" :key="m.id">
        <button type="button" class="group focus-visible:ring-ring/50 relative block aspect-square w-full overflow-hidden rounded-lg outline-none focus-visible:ring-[3px]" :aria-label="`Open ${m.title}`" @click="index = i">
          <img :src="m.src" :alt="m.title" loading="lazy" class="size-full object-cover transition-transform duration-300 group-hover:scale-105" />
          <span v-if="m.kind === 'video'" class="absolute inset-0 grid place-items-center bg-black/20"><PlayIcon class="size-10 fill-white text-white" /></span>
          <span class="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/60 to-transparent p-2 text-left text-xs font-medium text-white">{{ m.title }}</span>
        </button>
      </li>
    </ul>

    <ul v-else class="divide-y rounded-xl border">
      <li v-for="(m, i) in filtered" :key="m.id">
        <button type="button" class="hover:bg-muted/50 flex w-full items-center gap-3 p-2 text-left" @click="index = i">
          <img :src="m.src" alt="" class="size-14 shrink-0 rounded object-cover" />
          <span class="min-w-0 flex-1">
            <span class="block truncate text-sm font-medium">{{ m.title }}</span>
            <span class="text-muted-foreground block text-xs">{{ formatDate(m.taken) }} · {{ m.width }}×{{ m.height }} · {{ formatBytes(m.size) }}</span>
          </span>
          <Badge variant="secondary" class="capitalize">{{ m.tag }}</Badge>
          <Badge v-if="m.kind === 'video'" variant="outline">Video</Badge>
        </button>
      </li>
    </ul>

    <Dialog v-model:open="lightboxOpen">
      <DialogContent class="max-w-[min(64rem,calc(100vw-2rem))] gap-3 p-3 sm:max-w-[min(64rem,calc(100vw-2rem))]" @keydown="onKey">
        <template v-if="current">
          <div class="relative grid place-items-center overflow-hidden rounded-md bg-black/90">
            <img :src="current.src" :alt="current.title" class="max-h-[70dvh] w-auto object-contain" />
            <div v-if="current.kind === 'video'" class="absolute inset-0 grid place-items-center bg-black/50 p-4 text-center text-white">
              <div class="space-y-2">
                <PlayIcon class="mx-auto size-12" />
                <p class="font-medium">Video placeholder</p>
                <p class="text-sm opacity-80">No sample video ships with the template. Point a &lt;video&gt; element at your own file here.</p>
              </div>
            </div>
            <Button variant="secondary" size="icon" class="absolute top-1/2 left-2 -translate-y-1/2 rounded-full opacity-80" aria-label="Previous" @click="step(-1)"><ChevronLeftIcon /></Button>
            <Button variant="secondary" size="icon" class="absolute top-1/2 right-2 -translate-y-1/2 rounded-full opacity-80" aria-label="Next" @click="step(1)"><ChevronRightIcon /></Button>
          </div>
          <div class="flex flex-wrap items-center justify-between gap-2 px-1">
            <div>
              <DialogTitle class="text-base">{{ current.title }}</DialogTitle>
              <DialogDescription>{{ index! + 1 }} / {{ filtered.length }} · {{ formatDate(current.taken) }} · {{ current.width }}×{{ current.height }}</DialogDescription>
            </div>
            <Button v-if="current.kind === 'image'" variant="outline" size="sm" @click="download"><DownloadIcon /> Download</Button>
          </div>
        </template>
      </DialogContent>
    </Dialog>
  </div>
</template>
