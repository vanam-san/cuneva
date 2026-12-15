<script setup lang="ts">
import { FileInputIcon, FolderOpenIcon, FolderSearchIcon, SaveIcon } from '@lucide/vue'
import { ref } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { useNativeAction } from '@/composables/useNativeAction'
import { db } from '@/services/db'
import { formatBytes } from '@/lib/format'
import { MAX_PREVIEW_BYTES, fileSize, listDirectory, pickDirectory, pickFile, readText, sandbox, saveAs } from '@/services/native'
import NativeCard from './NativeCard.vue'

const { busy, run } = useNativeAction()
const text = ref('Hello from Tauri Vue UI Template!\n')
const opened = ref<{ name: string; path: string; preview: string } | null>(null)
const folder = ref<{ path: string; count: number; dirs: number } | null>(null)
const sandboxFiles = ref<string[] | null>(null)

const record = (message: string) => void db.activityAdd('files', message).catch(() => {})

async function openFile() {
  await run('Open file', async () => {
    const file = await pickFile([{ name: 'Text', extensions: ['txt', 'md', 'json', 'csv', 'log', 'ts', 'rs'] }])
    if (!file) return
    if ((await fileSize(file.path)) > MAX_PREVIEW_BYTES) throw new Error(`${file.name} is larger than ${formatBytes(MAX_PREVIEW_BYTES)}`)
    const content = await readText(file.path)
    opened.value = { ...file, preview: content.slice(0, 2000) }
    text.value = content.slice(0, 20000)
    record(`Opened ${file.name}`)
  })
}

async function saveFile() {
  await run('Save file', async () => {
    const path = await saveAs('note.txt', text.value, [{ name: 'Text', extensions: ['txt'] }])
    if (path) {
      toast.success('Saved', { description: path })
      record(`Saved ${path}`)
    }
  })
}

async function chooseFolder() {
  await run('Pick folder', async () => {
    const path = await pickDirectory()
    if (!path) return
    const items = await listDirectory(path)
    folder.value = { path, count: items.length, dirs: items.filter((i) => i.isDirectory).length }
  })
}

async function sandboxRoundTrip() {
  await run('Sandbox write/read', async () => {
    const name = `demo-${new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-')}.txt`
    await sandbox.write(name, text.value)
    const back = await sandbox.read(name)
    if (back !== text.value) throw new Error('read-back mismatch')
    sandboxFiles.value = (await sandbox.list()).sort().reverse()
    toast.success('Written and read back', { description: `sandbox/${name}` })
    record(`Wrote sandbox/${name}`)
  })
}
</script>

<template>
  <NativeCard title="Files & dialogs" description="Open/save dialogs, a folder picker, and read/write in the app sandbox." :icon="FileInputIcon" support="all">
    <div class="space-y-1.5">
      <Label for="native-text">Text to save</Label>
      <Textarea id="native-text" v-model="text" rows="3" class="font-mono text-xs" />
    </div>
    <div class="flex flex-wrap gap-2">
      <Button size="sm" variant="outline" :disabled="busy" @click="openFile"><FolderOpenIcon /> Open…</Button>
      <Button size="sm" variant="outline" :disabled="busy" @click="saveFile"><SaveIcon /> Save as…</Button>
      <Button size="sm" variant="outline" :disabled="busy" @click="chooseFolder"><FolderSearchIcon /> Pick folder…</Button>
      <Button size="sm" :disabled="busy" @click="sandboxRoundTrip">Sandbox write + read</Button>
    </div>
    <div v-if="opened" class="space-y-1">
      <p class="truncate text-xs"><span class="text-muted-foreground">Opened:</span> {{ opened.path }}</p>
      <pre tabindex="0" role="region" aria-label="Opened file preview" class="bg-muted max-h-32 overflow-auto rounded-md p-2 text-xs whitespace-pre-wrap focus-visible:ring-ring/50 outline-none focus-visible:ring-[3px]">{{ opened.preview || '(empty file)' }}</pre>
    </div>
    <p v-if="folder" class="text-xs">
      <span class="text-muted-foreground">Folder:</span> {{ folder.path }} — {{ folder.count }} item(s), {{ folder.dirs }} folder(s).
      Browse it in the File Manager's “This device” tab.
    </p>
    <p v-if="sandboxFiles" class="text-muted-foreground text-xs">Sandbox: {{ sandboxFiles.length }} file(s); newest {{ sandboxFiles[0] }}</p>
    <p class="text-muted-foreground text-xs">Without a dialog, file access is limited to the app's sandbox folder. Files and folders you pick are added to the allowed scope.</p>
  </NativeCard>
</template>
