<script setup lang="ts">
import { DatabaseIcon, RefreshCwIcon, RotateCcwIcon, ShrinkIcon } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useConfirm } from '@/composables/useConfirm'
import { useNativeAction } from '@/composables/useNativeAction'
import { formatBytes } from '@/lib/format'
import { db, type DbInfo } from '@/services/db'
import { isSupported } from '@/services/native'
import { resetDemoData, storageStatus } from '@/services/storage'

const { busy, run } = useNativeAction()
const confirm = useConfirm()
const info = ref<DbInfo | null>(null)
const native = isSupported('all')

async function refresh() {
  info.value = (await run('Read database info', () => db.info())) ?? info.value
}

async function vacuum() {
  await run('Compact database', () => db.vacuum())
  toast.success('Database compacted')
  await refresh()
}

async function reset() {
  const ok = await confirm({
    title: 'Reset demo data?',
    description: 'Clears saved demo state, restores the demo notes and restarts the activity history. Settings are kept.',
    confirmLabel: 'Reset',
    destructive: true,
  })
  if (!ok) return
  const cleared = await run('Reset demo data', () => resetDemoData())
  if (cleared !== undefined) toast.success('Demo data reset')
  await refresh()
}

onMounted(() => {
  if (native) void refresh()
})
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base"><DatabaseIcon class="size-4" /> Storage backend</CardTitle>
        <CardDescription>Where settings and demo data are saved.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-2 text-sm">
        <p>
          <Badge variant="secondary">{{ storageStatus.backend === 'sqlite' ? 'SQLite' : 'Browser localStorage' }}</Badge>
          <span class="text-muted-foreground ml-2">
            {{ storageStatus.backend === 'sqlite' ? 'Local database file, works offline.' : 'Used in the browser preview, or if the database could not be opened.' }}
          </span>
        </p>
        <p v-if="storageStatus.imported" class="text-muted-foreground">Imported {{ storageStatus.imported }} item(s) from browser storage on first launch.</p>
        <p v-if="storageStatus.error" class="text-destructive" role="alert">{{ storageStatus.error }}</p>
      </CardContent>
    </Card>

    <Card v-if="native">
      <CardHeader class="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle class="text-base">SQLite database</CardTitle>
          <CardDescription>Schema migrations run automatically at startup.</CardDescription>
        </div>
        <Button size="sm" variant="outline" :disabled="busy" aria-label="Refresh database info" @click="refresh"><RefreshCwIcon /></Button>
      </CardHeader>
      <CardContent v-if="info" class="space-y-4 text-sm">
        <dl class="divide-y">
          <div class="flex justify-between gap-4 py-2"><dt class="text-muted-foreground">Schema version</dt><dd class="font-mono" data-testid="schema-version">{{ info.schemaVersion }} / {{ info.latestVersion }}</dd></div>
          <div class="flex justify-between gap-4 py-2"><dt class="text-muted-foreground">SQLite</dt><dd class="font-mono">{{ info.sqliteVersion }} · {{ info.journalMode }}</dd></div>
          <div class="flex justify-between gap-4 py-2"><dt class="text-muted-foreground">Size</dt><dd class="font-mono">{{ formatBytes(info.sizeBytes) }}</dd></div>
          <div class="flex justify-between gap-4 py-2"><dt class="text-muted-foreground shrink-0">File</dt><dd class="min-w-0 truncate font-mono text-xs leading-5" :title="info.path">{{ info.path }}</dd></div>
        </dl>
        <table class="w-full text-left text-sm">
          <caption class="sr-only">Rows per table</caption>
          <thead class="text-muted-foreground text-xs"><tr><th class="py-1 font-medium">Table</th><th class="py-1 text-right font-medium">Rows</th></tr></thead>
          <tbody class="divide-y">
            <tr v-for="t in info.tables" :key="t.name"><td class="py-1.5 font-mono">{{ t.name }}</td><td class="py-1.5 text-right tabular-nums">{{ t.rows }}</td></tr>
          </tbody>
        </table>
        <div class="flex flex-wrap gap-2">
          <Button size="sm" variant="outline" :disabled="busy" @click="vacuum"><ShrinkIcon /> Compact (VACUUM)</Button>
          <Button size="sm" variant="destructive" :disabled="busy" @click="reset"><RotateCcwIcon /> Reset demo data</Button>
        </div>
      </CardContent>
    </Card>
    <p v-else class="text-muted-foreground rounded-lg border border-dashed p-4 text-sm" role="status">
      The SQLite database is part of the desktop and Android app. In the browser preview, data stays in localStorage.
    </p>
  </div>
</template>
