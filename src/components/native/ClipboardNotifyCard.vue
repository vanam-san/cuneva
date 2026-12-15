<script setup lang="ts">
import { BellIcon, ClipboardCopyIcon, ClipboardIcon, ClipboardPasteIcon } from '@lucide/vue'
import { ref } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useNativeAction } from '@/composables/useNativeAction'
import { copyText, notify, pasteText } from '@/services/native'
import NativeCard from './NativeCard.vue'

const { busy, run } = useNativeAction()
const clip = ref('Copied with the clipboard plugin')
const pasted = ref<string | null>(null)
const title = ref('Hello from Tauri')
const body = ref('This is a system notification.')
const status = ref<string | null>(null)

async function copy() {
  await run('Copy', async () => {
    await copyText(clip.value)
    toast.success('Copied to the clipboard')
  })
}

async function paste() {
  await run('Paste', async () => {
    pasted.value = await pasteText()
  })
}

async function send() {
  await run('Notification', async () => {
    const result = await notify(title.value.trim() || 'Notification', body.value.trim())
    status.value = result === 'sent' ? 'Notification sent.' : 'Permission denied — enable notifications for this app in your system settings.'
    if (result === 'denied') toast.warning('Notification permission denied')
  })
}
</script>

<template>
  <NativeCard title="Clipboard & notifications" description="System clipboard and native notifications, with permission handling." :icon="ClipboardIcon" support="all" fallback>
    <div class="space-y-1.5">
      <Label for="clip-text">Clipboard text</Label>
      <div class="flex gap-2">
        <Input id="clip-text" v-model="clip" class="min-w-0" />
        <Button size="sm" variant="outline" :disabled="busy" aria-label="Copy" @click="copy"><ClipboardCopyIcon /></Button>
        <Button size="sm" variant="outline" :disabled="busy" aria-label="Paste" @click="paste"><ClipboardPasteIcon /></Button>
      </div>
      <p v-if="pasted !== null" class="text-xs"><span class="text-muted-foreground">Pasted:</span> {{ pasted || '(clipboard is empty)' }}</p>
    </div>
    <div class="space-y-1.5">
      <Label for="notif-title">Notification</Label>
      <Input id="notif-title" v-model="title" maxlength="80" placeholder="Title" />
      <Input v-model="body" maxlength="200" placeholder="Body" aria-label="Notification body" />
      <Button size="sm" :disabled="busy" @click="send"><BellIcon /> Send notification</Button>
      <p v-if="status" class="text-muted-foreground text-xs" role="status">{{ status }}</p>
    </div>
  </NativeCard>
</template>
