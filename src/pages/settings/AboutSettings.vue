<script setup lang="ts">
import { CopyIcon } from '@lucide/vue'
import { useClipboard } from '@vueuse/core'
import { computed } from 'vue'
import { toast } from 'vue-sonner'
import AppLogo from '@/components/shared/AppLogo.vue'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import { useAppInfo } from '@/composables/useAppInfo'
import { BUILD_PLATFORM } from '@/composables/usePlatform'

const props = defineProps<{ variant: 'about' | 'updates' }>()
const { info, error, loading } = useAppInfo()
const { copy, isSupported } = useClipboard()

const rows = computed(() => [
  { label: 'Version', value: info.value.version },
  { label: 'Identifier', value: info.value.identifier },
  { label: 'Operating system', value: info.value.os },
  { label: 'OS family', value: info.value.family },
  { label: 'Architecture', value: info.value.arch },
  { label: 'Build platform', value: BUILD_PLATFORM ?? 'web (no Tauri build)' },
  { label: 'Build type', value: info.value.debug ? 'Debug' : 'Release' },
  { label: 'Info source', value: info.value.source === 'native' ? 'Rust backend (app_info)' : 'Browser preview' },
])

async function copyDetails() {
  await copy(rows.value.map((r) => `${r.label}: ${r.value}`).join('\n'))
  toast.success('Build details copied')
}
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardContent class="flex flex-col items-start gap-4 pt-6 sm:flex-row sm:items-center">
        <AppLogo :size="56" />
        <div class="flex-1">
          <h2 class="text-lg font-semibold">{{ info.name }}</h2>
          <p class="text-muted-foreground text-sm">Cross-platform Tauri + Vue UI template and component showcase.</p>
        </div>
        <Badge variant="secondary" class="font-mono text-sm">v{{ info.version }}</Badge>
      </CardContent>
    </Card>

    <PhaseNotice v-if="props.variant === 'updates'" :phase="5" feature="Release checks and downloadable artifacts" />

    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle class="text-base">{{ props.variant === 'updates' ? 'Installed version' : 'Build information' }}</CardTitle>
          <CardDescription>Reported at runtime; unavailable values are not guessed.</CardDescription>
        </div>
        <Button v-if="isSupported" variant="outline" size="sm" @click="copyDetails">
          <CopyIcon class="size-4" />
          Copy
        </Button>
      </CardHeader>
      <CardContent>
        <p v-if="error" class="text-destructive mb-3 text-sm" role="alert">Could not read native app info: {{ error }}</p>
        <dl class="divide-y text-sm">
          <div v-for="row in rows" :key="row.label" class="flex justify-between gap-4 py-2.5">
            <dt class="text-muted-foreground">{{ row.label }}</dt>
            <dd class="min-w-0 truncate text-right font-mono">
              <Skeleton v-if="loading" class="h-4 w-24" />
              <template v-else>{{ row.value }}</template>
            </dd>
          </div>
        </dl>
      </CardContent>
    </Card>
  </div>
</template>
