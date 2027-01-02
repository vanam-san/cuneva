<script setup lang="ts">
import { ChevronRightIcon, DatabaseBackupIcon, FileUpIcon, HardDriveIcon, TriangleAlertIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { runtimePlatform } from '@/services/native'

/**
 * Settings › Data (PROJECT_SHEET §4: backup, restore, wipe). Backup, restore and export live on
 * their own pages; this page points to them and says where the data is kept. Erasing everything
 * is left to the system (Android's "Clear storage", or deleting the app's folder on a computer), which
 * also removes the admin password.
 */
const platform = runtimePlatform()
const isComputer = platform === 'windows' || platform === 'linux'

const links = [
  {
    to: '/backup',
    icon: DatabaseBackupIcon,
    title: 'Back up and restore',
    text: 'Save a .cunevabak file, restore one, and manage the automatic backups on this device.',
  },
  {
    to: '/import',
    icon: FileUpIcon,
    title: 'Import and export',
    text: 'Bring in bank statements, and export transactions as CSV, Excel or JSON.',
  },
]
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <HardDriveIcon class="size-4" aria-hidden="true" /> Where your data is
        </CardTitle>
        <CardDescription>Everything stays in Cuneva's private storage on this device.</CardDescription>
      </CardHeader>
      <CardContent class="text-muted-foreground space-y-2 text-sm">
        <p>
          Cuneva has no account and no server, and it sends nothing over the internet.
          <template v-if="!isComputer">Android's own cloud backup is switched off for it.</template>
        </p>
        <p>To move to another phone, tablet or computer, save a backup file and restore it there. That replaces everything on the other device.</p>
      </CardContent>
    </Card>

    <ul class="grid grid-cols-1 gap-2">
      <li v-for="l in links" :key="l.to">
        <RouterLink
          :to="l.to"
          class="bg-card hover:bg-muted/50 focus-visible:ring-ring flex items-center gap-3 rounded-lg border p-4 transition-colors outline-none focus-visible:ring-2"
        >
          <component :is="l.icon" class="text-muted-foreground size-5 shrink-0" aria-hidden="true" />
          <div class="min-w-0 flex-1">
            <p class="font-medium">{{ l.title }}</p>
            <p class="text-muted-foreground text-sm">{{ l.text }}</p>
          </div>
          <ChevronRightIcon class="text-muted-foreground size-4 shrink-0" aria-hidden="true" />
        </RouterLink>
      </li>
    </ul>

    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <TriangleAlertIcon class="size-4" aria-hidden="true" /> Erase everything
        </CardTitle>
        <CardDescription>Removes all accounts, transactions, backups on this device and the admin password.</CardDescription>
      </CardHeader>
      <CardContent class="text-muted-foreground space-y-2 text-sm">
        <p v-if="platform === 'windows'">
          Save a backup file first if you may want the data again. Then close Cuneva and delete the folders <code>%APPDATA%\dev.vanam.cuneva</code> and
          <code>%LOCALAPPDATA%\dev.vanam.cuneva</code>.
        </p>
        <p v-else-if="platform === 'linux'">
          Save a backup file first if you may want the data again. Then close Cuneva and delete the folder <code>~/.local/share/dev.vanam.cuneva</code>.
        </p>
        <p v-else>Save a backup file first if you may want the data again. Then open Android Settings › Apps › Cuneva › Storage and tap Clear storage.</p>
        <p>Cuneva then starts as new. You can restore a backup there and choose a new admin password.</p>
      </CardContent>
    </Card>
  </div>
</template>
