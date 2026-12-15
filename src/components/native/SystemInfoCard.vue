<script setup lang="ts">
import { CpuIcon, WifiIcon, WifiOffIcon } from '@lucide/vue'
import { useOnline } from '@vueuse/core'
import { computed, onMounted, ref } from 'vue'
import { Skeleton } from '@/components/ui/skeleton'
import { useAppInfo } from '@/composables/useAppInfo'
import { BUILD_PLATFORM, isTauri } from '@/composables/usePlatform'
import { errorMessage } from '@/services/db'
import { isMobilePlatform, osDetails, runtimePlatform, type OsDetails } from '@/services/native'
import NativeCard from './NativeCard.vue'

const { info, loading } = useAppInfo()
const online = useOnline()
const os = ref<OsDetails | null>(null)
const osError = ref<string | null>(null)

onMounted(async () => {
  if (!isTauri()) return
  try {
    os.value = await osDetails()
  } catch (e) {
    osError.value = errorMessage(e)
  }
})

const rows = computed(() => [
  { label: 'Application', value: `${info.value.name} v${info.value.version}` },
  { label: 'Identifier', value: info.value.identifier },
  { label: 'Runtime platform', value: runtimePlatform() },
  { label: 'Form factor', value: runtimePlatform() === 'web' ? 'browser' : isMobilePlatform() ? 'mobile' : 'desktop' },
  { label: 'Build platform', value: BUILD_PLATFORM ?? 'web' },
  { label: 'OS', value: os.value ? `${os.value.type} ${os.value.version}` : info.value.os },
  { label: 'Architecture', value: os.value?.arch ?? info.value.arch },
  { label: 'OS locale', value: os.value?.locale ?? navigator.language },
  { label: 'Build type', value: info.value.debug ? 'Debug' : 'Release' },
])
</script>

<template>
  <NativeCard title="App & platform" description="Version, OS and platform detection from Rust and the OS plugin." :icon="CpuIcon" support="all" fallback>
    <dl class="divide-y text-sm">
      <div v-for="row in rows" :key="row.label" class="flex justify-between gap-4 py-2">
        <dt class="text-muted-foreground">{{ row.label }}</dt>
        <dd class="min-w-0 truncate text-right font-mono text-xs leading-5">
          <Skeleton v-if="loading" class="h-4 w-24" />
          <template v-else>{{ row.value }}</template>
        </dd>
      </div>
    </dl>
    <p v-if="osError" class="text-destructive text-sm" role="alert">{{ osError }}</p>
    <p class="flex items-center gap-2 text-sm" role="status" aria-live="polite">
      <WifiIcon v-if="online" class="text-success size-4" />
      <WifiOffIcon v-else class="text-destructive size-4" />
      Network: <strong>{{ online ? 'online' : 'offline' }}</strong>
      <span class="text-muted-foreground text-xs">(browser connectivity signal; best-effort)</span>
    </p>
  </NativeCard>
</template>
