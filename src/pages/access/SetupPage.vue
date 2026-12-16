<script setup lang="ts">
import { ArrowLeftIcon, CheckIcon, KeyRoundIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'

const steps = [
  'Create a new data file, or restore one from a .cunevabak backup',
  'Choose the base currency (INR by default)',
  'Set the admin password, entered twice',
]
</script>

<template>
  <div class="w-full max-w-md space-y-6">
    <div class="flex flex-col items-center gap-3 text-center">
      <AppLogo :size="56" />
      <h1 class="text-2xl font-semibold">Set up Cuneva</h1>
      <p class="text-muted-foreground text-sm">Your records stay on this device, in a file you own.</p>
    </div>

    <PhaseNotice :phase="3" feature="First-run setup" />

    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <KeyRoundIcon class="size-4" aria-hidden="true" />
          What setup will ask for
        </CardTitle>
        <CardDescription>The admin password locks the app. It is not encryption.</CardDescription>
      </CardHeader>
      <CardContent>
        <ol class="space-y-2">
          <li v-for="step in steps" :key="step" class="flex items-start gap-2 text-sm">
            <CheckIcon class="text-primary mt-0.5 size-4 shrink-0" aria-hidden="true" />
            {{ step }}
          </li>
        </ol>
      </CardContent>
    </Card>

    <RouterLink to="/" class="text-primary inline-flex items-center gap-1 text-sm hover:underline">
      <ArrowLeftIcon class="size-4" aria-hidden="true" />
      Back to the app
    </RouterLink>
  </div>
</template>
