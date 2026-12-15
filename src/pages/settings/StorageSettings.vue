<script setup lang="ts">
import { AlertCircleIcon, HardDriveIcon, RefreshCwIcon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Progress } from '@/components/ui/progress'
import { Skeleton } from '@/components/ui/skeleton'
import { useNativeAction } from '@/composables/useNativeAction'
import { formatBytes } from '@/lib/format'
import { system, type StorageItem } from '@/services/db'
import { isSupported } from '@/services/native'

const { busy, lastError, run } = useNativeAction()
const items = ref<StorageItem[]>([])
const quota = ref<{ usage: number; quota: number } | null>(null)
const native = isSupported('all')

/** Bytes used by this app's own keys in localStorage (UTF-16, 2 bytes per char). */
const localBytes = ref(0)
function measureLocal() {
  let total = 0
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i)
    if (key?.startsWith('uitemplate:')) total += (key.length + (localStorage.getItem(key)?.length ?? 0)) * 2
  }
  localBytes.value = total
}

async function refresh() {
  measureLocal()
  if (navigator.storage?.estimate) {
    // The estimate is optional information; leave it out if the WebView refuses.
    const e = await navigator.storage.estimate().catch(() => null)
    quota.value = e ? { usage: e.usage ?? 0, quota: e.quota ?? 0 } : null
  }
  if (native) items.value = (await run('Read storage usage', () => system.storageInfo())) ?? items.value
}

const quotaPercent = computed(() => (quota.value?.quota ? Math.min(100, (quota.value.usage / quota.value.quota) * 100) : 0))

onMounted(() => void refresh())
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle class="flex items-center gap-2 text-base"><HardDriveIcon class="size-4" /> App folders</CardTitle>
          <CardDescription>Disk space used by the app's data, logs and cache folders.</CardDescription>
        </div>
        <Button size="sm" variant="outline" :disabled="busy" aria-label="Refresh storage usage" @click="refresh"><RefreshCwIcon /></Button>
      </CardHeader>
      <CardContent class="text-sm">
        <Alert v-if="native && lastError" variant="destructive" class="mb-3">
          <AlertCircleIcon />
          <AlertTitle>Could not read folder sizes</AlertTitle>
          <AlertDescription>{{ lastError }}</AlertDescription>
        </Alert>
        <div v-if="native && busy && !items.length" class="space-y-3 py-2" role="status" aria-label="Loading folder sizes">
          <Skeleton v-for="i in 3" :key="i" class="h-9 w-full" />
        </div>
        <dl v-else-if="native" class="divide-y">
          <!-- dt/dd must be direct children of the wrapping div (valid <dl> grouping). -->
          <div v-for="item in items" :key="item.label" class="grid grid-cols-[1fr_auto] gap-x-4 py-2">
            <dt>{{ item.label }}</dt>
            <dd class="font-mono tabular-nums">{{ formatBytes(item.bytes) }}</dd>
            <dd class="text-muted-foreground col-span-2 truncate font-mono text-xs" :title="item.path">{{ item.path }}</dd>
          </div>
        </dl>
        <p v-else class="text-muted-foreground" role="status">Folder sizes are reported by the desktop and Android app.</p>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Web storage</CardTitle>
        <CardDescription>Appearance is kept in localStorage so the theme applies before the first paint.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-3 text-sm">
        <div class="flex justify-between"><span>This app's localStorage keys</span><span class="font-mono">{{ formatBytes(localBytes) }}</span></div>
        <div v-if="quota" class="space-y-1">
          <div class="flex justify-between"><span>WebView storage estimate</span><span class="font-mono">{{ formatBytes(quota.usage) }} of {{ formatBytes(quota.quota) }}</span></div>
          <Progress :model-value="quotaPercent" aria-label="WebView storage used" />
        </div>
        <p class="text-muted-foreground text-xs">To clear demo data, use Settings → General → Reset demo data.</p>
      </CardContent>
    </Card>
  </div>
</template>
