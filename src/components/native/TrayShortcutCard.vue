<script setup lang="ts">
import { KeyboardIcon } from '@lucide/vue'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Kbd } from '@/components/ui/kbd'
import { useNativeAction } from '@/composables/useNativeAction'
import { system } from '@/services/db'
import { focusWindow, isSupported, log, registerShortcut, unregisterShortcut } from '@/services/native'
import NativeCard from './NativeCard.vue'

const SHORTCUT = 'CommandOrControl+Shift+U'
const { busy, run } = useNativeAction()
const registered = ref(false)
const presses = ref(0)
const tray = ref<boolean | null>(null)

async function toggle() {
  if (registered.value) {
    await run('Unregister shortcut', () => unregisterShortcut(SHORTCUT))
    registered.value = false
    return
  }
  const ok = await run('Register shortcut', async () => {
    await registerShortcut(SHORTCUT, () => {
      presses.value++
      void focusWindow()
      toast.success('Global shortcut pressed', { description: SHORTCUT })
      void log('info', `Global shortcut ${SHORTCUT} pressed`)
    })
    return true
  })
  registered.value = ok === true
}

onMounted(async () => {
  if (isSupported('desktop')) tray.value = (await run('Tray status', () => system.trayAvailable())) ?? false
})
// Shortcuts are system-wide; release this demo one when leaving the page.
onBeforeUnmount(() => {
  if (registered.value) void unregisterShortcut(SHORTCUT)
})
</script>

<template>
  <NativeCard title="Tray & global shortcut" description="A system tray menu and a system-wide keyboard shortcut." :icon="KeyboardIcon" support="desktop">
    <div class="flex items-center justify-between gap-2 text-sm">
      <span>System tray icon</span>
      <Badge :variant="tray ? 'secondary' : 'outline'">{{ tray === null ? 'checking…' : tray ? 'active' : 'unavailable' }}</Badge>
    </div>
    <p class="text-muted-foreground text-xs">
      Right-click the tray icon for Show, Hide and Quit; left-click shows the window. Some Linux desktops have no tray host.
    </p>
    <div class="flex flex-wrap items-center gap-2 text-sm">
      <Kbd>Ctrl/⌘</Kbd>+<Kbd>Shift</Kbd>+<Kbd>U</Kbd>
      <Button size="sm" :variant="registered ? 'outline' : 'default'" :disabled="busy" @click="toggle">
        {{ registered ? 'Unregister' : 'Register' }}
      </Button>
    </div>
    <p class="text-muted-foreground text-xs" role="status">
      {{ registered ? `Registered: works even when the app is in the background. Pressed ${presses} time(s).` : 'Not registered.' }}
    </p>
  </NativeCard>
</template>
