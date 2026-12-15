<script setup lang="ts">
import { AlertTriangleIcon, RotateCwIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import { Button } from '@/components/ui/button'

/** Shown in place of a page or layout that failed to load or render. */
withDefaults(
  defineProps<{
    title?: string
    message?: string | null
    retryLabel?: string
    /** Show a link back to the dashboard. Needs the router, so layouts turn it off. */
    homeLink?: boolean
  }>(),
  { title: 'This section failed to load', message: null, retryLabel: 'Try again', homeLink: true },
)
defineEmits<{ retry: [] }>()
</script>

<template>
  <div role="alert" class="grid min-h-[60vh] place-items-center p-6 text-center" data-testid="load-error">
    <div class="max-w-md space-y-4">
      <AlertTriangleIcon class="text-destructive mx-auto size-12" aria-hidden="true" />
      <h1 class="text-2xl font-semibold">{{ title }}</h1>
      <p class="text-muted-foreground text-sm">
        The rest of the app still works. The error has been written to the log.
      </p>
      <p v-if="message" class="bg-muted rounded-md p-3 text-left font-mono text-xs break-words">{{ message }}</p>
      <div class="flex flex-wrap justify-center gap-2">
        <Button @click="$emit('retry')">
          <RotateCwIcon aria-hidden="true" />
          {{ retryLabel }}
        </Button>
        <Button v-if="homeLink" variant="outline" as-child>
          <RouterLink to="/">Back to dashboard</RouterLink>
        </Button>
      </div>
    </div>
  </div>
</template>
