<script setup lang="ts">
import { ArrowLeftIcon, LockKeyholeIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
</script>

<template>
  <div class="w-full max-w-md space-y-6">
    <div class="flex flex-col items-center gap-3 text-center">
      <AppLogo :size="56" />
      <h1 class="text-2xl font-semibold">Cuneva is locked</h1>
      <p class="text-muted-foreground text-sm">Enter the admin password to open your records.</p>
    </div>

    <PhaseNotice :phase="3" feature="The unlock screen" />

    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <LockKeyholeIcon class="size-4" aria-hidden="true" />
          How the lock will work
        </CardTitle>
        <CardDescription>Forgot the password? Reinstall and restore a backup to set a new one.</CardDescription>
      </CardHeader>
      <CardContent class="text-muted-foreground space-y-2 text-sm">
        <p>The app locks after a period of inactivity, and on request.</p>
        <p>Repeated wrong passwords make each new try wait longer.</p>
      </CardContent>
    </Card>

    <RouterLink to="/" class="text-primary inline-flex items-center gap-1 text-sm hover:underline">
      <ArrowLeftIcon class="size-4" aria-hidden="true" />
      Back to the app
    </RouterLink>
  </div>
</template>
