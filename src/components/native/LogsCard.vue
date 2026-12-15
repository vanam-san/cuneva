<script setup lang="ts">
import { RefreshCwIcon, ScrollTextIcon, SendIcon } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { useNativeAction } from '@/composables/useNativeAction'
import { system, type LogTail } from '@/services/db'
import { isSupported, log, type LogLevel } from '@/services/native'
import NativeCard from './NativeCard.vue'

const props = withDefaults(defineProps<{ lines?: number }>(), { lines: 60 })
const { busy, run } = useNativeAction()
const tail = ref<LogTail | null>(null)
const level = ref<LogLevel>('info')
const message = ref('Hello from the log demo')

async function refresh() {
  tail.value = (await run('Read logs', () => system.readRecentLogs(props.lines))) ?? tail.value
}

async function write() {
  if (!message.value.trim()) return
  await log(level.value, message.value.trim())
  await refresh()
}

onMounted(() => {
  if (isSupported('all')) void refresh()
})
</script>

<template>
  <NativeCard title="Logging" description="Write to the native log file and read back its newest lines." :icon="ScrollTextIcon" support="all">
    <form class="flex flex-wrap gap-2" @submit.prevent="write">
      <NativeSelect v-model="level" aria-label="Log level" class="w-28">
        <NativeSelectOption v-for="l in ['debug', 'info', 'warn', 'error']" :key="l" :value="l">{{ l }}</NativeSelectOption>
      </NativeSelect>
      <Input v-model="message" maxlength="300" aria-label="Log message" class="min-w-0 flex-1" />
      <Button size="sm" type="submit" :disabled="busy"><SendIcon /> Write</Button>
      <Button size="sm" type="button" variant="outline" :disabled="busy" aria-label="Refresh log" @click="refresh"><RefreshCwIcon /></Button>
    </form>
    <p v-if="tail?.path" class="text-muted-foreground truncate text-xs">{{ tail.path }}</p>
    <pre tabindex="0" role="region" class="bg-muted max-h-64 overflow-auto rounded-md p-2 font-mono text-[11px] leading-4 whitespace-pre-wrap focus-visible:ring-ring/50 outline-none focus-visible:ring-[3px]" aria-label="Recent log lines">{{ tail?.lines.length ? tail.lines.join('\n') : 'No log lines yet.' }}</pre>
  </NativeCard>
</template>
