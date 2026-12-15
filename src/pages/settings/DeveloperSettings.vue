<script setup lang="ts">
import { CodeIcon, ZapIcon } from '@lucide/vue'
import { ref } from 'vue'
import LogsCard from '@/components/native/LogsCard.vue'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useNativeAction } from '@/composables/useNativeAction'
import { BUILD_PLATFORM, IS_MOBILE_BUILD, isTauri } from '@/composables/usePlatform'
import { system } from '@/services/db'
import { isSupported, runtimePlatform } from '@/services/native'
import { storageBackend } from '@/services/storage'

const { busy, run } = useNativeAction()
const ping = ref<{ ms: number; echo: string } | null>(null)

async function doPing() {
  const start = performance.now()
  const pong = await run('IPC ping', () => system.ping(`ping ${new Date().toISOString()}`))
  if (pong) ping.value = { ms: Math.round((performance.now() - start) * 10) / 10, echo: pong.echo }
}

const env = [
  { label: 'Inside Tauri', value: String(isTauri()) },
  { label: 'Runtime platform', value: runtimePlatform() },
  { label: 'Build platform (TAURI_ENV_PLATFORM)', value: BUILD_PLATFORM ?? '—' },
  { label: 'Mobile build', value: String(IS_MOBILE_BUILD) },
  { label: 'Vite mode', value: import.meta.env.MODE },
  { label: 'Storage backend', value: storageBackend() },
  { label: 'User agent', value: navigator.userAgent },
]
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base"><CodeIcon class="size-4" /> Environment</CardTitle>
        <CardDescription>Values the frontend sees at runtime.</CardDescription>
      </CardHeader>
      <CardContent>
        <dl class="divide-y text-sm">
          <div v-for="row in env" :key="row.label" class="flex justify-between gap-4 py-2">
            <dt class="text-muted-foreground shrink-0">{{ row.label }}</dt>
            <dd class="min-w-0 truncate text-right font-mono text-xs leading-5" :title="row.value">{{ row.value }}</dd>
          </div>
        </dl>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">IPC round trip</CardTitle>
        <CardDescription>Calls the Rust <code>ipc_ping</code> command and measures the time.</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-wrap items-center gap-3 text-sm">
        <Button size="sm" :disabled="busy || !isSupported('all')" @click="doPing"><ZapIcon /> Ping</Button>
        <span v-if="!isSupported('all')" class="text-muted-foreground">Needs the Tauri app.</span>
        <span v-else-if="ping" role="status" class="font-mono text-xs">{{ ping.ms }} ms · “{{ ping.echo }}”</span>
      </CardContent>
    </Card>

    <LogsCard :lines="120" />
  </div>
</template>
