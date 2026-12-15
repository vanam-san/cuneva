<script setup lang="ts">
import { AppWindowIcon, LocateFixedIcon, MaximizeIcon, MinimizeIcon, RefreshCwIcon, XIcon } from '@lucide/vue'
import { onMounted, reactive, ref } from 'vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useConfirm } from '@/composables/useConfirm'
import { useNativeAction } from '@/composables/useNativeAction'
import { isSupported, windowControls } from '@/services/native'
import NativeCard from './NativeCard.vue'

const { busy, run } = useNativeAction()
const confirm = useConfirm()
const geometry = ref<Awaited<ReturnType<typeof windowControls.geometry>> | null>(null)
const size = reactive({ width: 1100, height: 760 })
const pos = reactive({ x: 80, y: 80 })

async function refresh() {
  geometry.value = (await run('Read window geometry', () => windowControls.geometry())) ?? geometry.value
}

async function act(label: string, fn: () => Promise<void>) {
  await run(label, fn)
  // Let the window manager apply the change before reading it back.
  setTimeout(() => void refresh(), 250)
}

async function close() {
  if (await confirm({ title: 'Close the window?', description: 'This quits the app. Use the tray icon to hide it instead.', confirmLabel: 'Close', destructive: true })) {
    await run('Close window', () => windowControls.close())
  }
}

onMounted(() => {
  if (isSupported('desktop')) void refresh()
})
</script>

<template>
  <NativeCard title="Window controls" description="Minimise, maximise, close, resize and position the main window." :icon="AppWindowIcon" support="desktop">
    <div class="flex flex-wrap gap-2">
      <Button size="sm" variant="outline" :disabled="busy" @click="act('Minimise', windowControls.minimize)"><MinimizeIcon /> Minimise</Button>
      <Button size="sm" variant="outline" :disabled="busy" @click="act('Maximise', windowControls.toggleMaximize)"><MaximizeIcon /> Toggle maximise</Button>
      <Button size="sm" variant="outline" :disabled="busy" @click="act('Center', windowControls.center)"><LocateFixedIcon /> Center</Button>
      <Button size="sm" variant="destructive" :disabled="busy" @click="close"><XIcon /> Close</Button>
    </div>
    <form class="flex flex-wrap items-end gap-2" @submit.prevent="act('Resize', () => windowControls.setSize(size.width, size.height))">
      <div class="space-y-1"><Label for="win-w">Width</Label><Input id="win-w" v-model.number="size.width" type="number" min="360" max="4000" class="w-24" /></div>
      <div class="space-y-1"><Label for="win-h">Height</Label><Input id="win-h" v-model.number="size.height" type="number" min="560" max="4000" class="w-24" /></div>
      <Button size="sm" type="submit" variant="outline" :disabled="busy">Resize</Button>
    </form>
    <form class="flex flex-wrap items-end gap-2" @submit.prevent="act('Move', () => windowControls.setPosition(pos.x, pos.y))">
      <div class="space-y-1"><Label for="win-x">X</Label><Input id="win-x" v-model.number="pos.x" type="number" class="w-24" /></div>
      <div class="space-y-1"><Label for="win-y">Y</Label><Input id="win-y" v-model.number="pos.y" type="number" class="w-24" /></div>
      <Button size="sm" type="submit" variant="outline" :disabled="busy">Move</Button>
    </form>
    <p class="flex items-center gap-2 text-xs" role="status">
      <span class="text-muted-foreground">Now:</span>
      <span v-if="geometry" class="font-mono">{{ geometry.width }}×{{ geometry.height }} at {{ geometry.x }},{{ geometry.y }}{{ geometry.maximized ? ' (maximised)' : '' }}</span>
      <Button size="icon-xs" variant="ghost" aria-label="Refresh window geometry" @click="refresh"><RefreshCwIcon /></Button>
    </p>
  </NativeCard>
</template>
