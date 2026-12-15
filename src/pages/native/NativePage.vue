<script setup lang="ts">
import { CpuIcon } from '@lucide/vue'
import ClipboardNotifyCard from '@/components/native/ClipboardNotifyCard.vue'
import FileDialogsCard from '@/components/native/FileDialogsCard.vue'
import LogsCard from '@/components/native/LogsCard.vue'
import SqliteNotesCard from '@/components/native/SqliteNotesCard.vue'
import SystemInfoCard from '@/components/native/SystemInfoCard.vue'
import TrayShortcutCard from '@/components/native/TrayShortcutCard.vue'
import WindowCard from '@/components/native/WindowCard.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { isTauri } from '@/composables/usePlatform'
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-4 p-4 sm:p-6 lg:p-8">
    <PageHeader
      title="Native Playground"
      description="Working Tauri APIs. Each card says where it runs; desktop-only features are hidden on Android instead of failing."
      :icon="CpuIcon"
    />
    <p v-if="!isTauri()" role="status" class="border-warning/40 bg-warning/10 rounded-lg border border-dashed px-4 py-3 text-sm">
      This is the browser preview. Native features run in the desktop or Android app (<code>bun run tauri dev</code>); cards with a browser fallback still work here.
    </p>
    <div class="grid gap-4 lg:grid-cols-2">
      <SystemInfoCard />
      <ClipboardNotifyCard />
      <SqliteNotesCard />
      <FileDialogsCard />
      <LogsCard />
      <WindowCard />
      <TrayShortcutCard />
    </div>
  </div>
</template>
