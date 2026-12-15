<script setup lang="ts">
import { FileIcon, UploadCloudIcon, XIcon } from '@lucide/vue'
import { ref } from 'vue'
import { Button } from '@/components/ui/button'
import { formatBytes } from '@/lib/format'

const props = withDefaults(
  defineProps<{ accept?: string; multiple?: boolean; maxSizeMb?: number; maxFiles?: number }>(),
  { multiple: true, maxSizeMb: 10, maxFiles: 10 },
)
const model = defineModel<File[]>({ default: () => [] })
const emit = defineEmits<{ rejected: [reasons: string[]] }>()
const dragging = ref(false)
const input = ref<HTMLInputElement>()

function matchesAccept(file: File): boolean {
  if (!props.accept) return true
  return props.accept.split(',').some((rule) => {
    const r = rule.trim()
    if (r.startsWith('.')) return file.name.toLowerCase().endsWith(r.toLowerCase())
    if (r.endsWith('/*')) return file.type.startsWith(r.slice(0, -1))
    return file.type === r
  })
}

function add(files: FileList | File[] | null | undefined) {
  if (!files) return
  const rejected: string[] = []
  const next = props.multiple ? [...model.value] : []
  for (const file of Array.from(files)) {
    if (!matchesAccept(file)) rejected.push(`${file.name}: unsupported type`)
    else if (file.size > props.maxSizeMb * 1024 * 1024) rejected.push(`${file.name}: larger than ${props.maxSizeMb} MB`)
    else if (next.length >= props.maxFiles) rejected.push(`${file.name}: limit of ${props.maxFiles} files`)
    else next.push(file)
  }
  model.value = next
  if (rejected.length) emit('rejected', rejected)
}

function onDrop(e: DragEvent) {
  dragging.value = false
  add(e.dataTransfer?.files)
}
</script>

<template>
  <div class="space-y-3">
    <div
      role="button"
      tabindex="0"
      class="hover:bg-muted/50 focus-visible:ring-ring/50 flex flex-col items-center justify-center gap-2 rounded-lg border-2 border-dashed px-4 py-8 text-center transition-colors outline-none focus-visible:ring-[3px]"
      :class="dragging ? 'border-primary bg-primary/5' : 'border-border'"
      aria-label="Upload files: drop files here or press Enter to browse"
      @click="input?.click()"
      @keydown.enter.prevent="input?.click()"
      @keydown.space.prevent="input?.click()"
      @dragover.prevent="dragging = true"
      @dragleave.prevent="dragging = false"
      @drop.prevent="onDrop"
    >
      <UploadCloudIcon class="text-muted-foreground size-8" />
      <p class="text-sm font-medium">Drop files here or <span class="text-primary">browse</span></p>
      <p class="text-muted-foreground text-xs">{{ accept ?? 'Any file type' }} · up to {{ maxSizeMb }} MB each</p>
    </div>
    <!-- Kept outside the drop zone (no nested controls) and out of the accessibility tree: the zone is the control. -->
    <input ref="input" type="file" class="hidden" aria-label="Choose files" :accept="accept" :multiple="multiple" @change="add(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''" />
    <ul v-if="model.length" class="divide-y rounded-lg border">
      <li v-for="(file, i) in model" :key="`${file.name}-${i}`" class="flex items-center gap-3 px-3 py-2 text-sm">
        <FileIcon class="text-muted-foreground size-4 shrink-0" />
        <span class="min-w-0 flex-1 truncate">{{ file.name }}</span>
        <span class="text-muted-foreground text-xs tabular-nums">{{ formatBytes(file.size) }}</span>
        <Button variant="ghost" size="icon-sm" :aria-label="`Remove ${file.name}`" @click="model = model.filter((_, j) => j !== i)"><XIcon /></Button>
      </li>
    </ul>
  </div>
</template>
