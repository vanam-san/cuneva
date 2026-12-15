<script setup lang="ts">
import { CompassIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import { Button } from '@/components/ui/button'
</script>

<template>
  <div class="grid min-h-[60vh] place-items-center p-6 text-center">
    <div class="max-w-sm space-y-4">
      <CompassIcon class="text-muted-foreground mx-auto size-12" />
      <h1 class="text-2xl font-semibold">Page not found</h1>
      <p class="text-muted-foreground text-sm">The page you are looking for does not exist or has moved.</p>
      <Button as-child>
        <RouterLink to="/">Back to dashboard</RouterLink>
      </Button>
    </div>
  </div>
</template>
