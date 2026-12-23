<script setup lang="ts">
import { ArrowRightIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'

/** The frame of a dashboard panel: title, a link to its page, and an error with a retry. */
defineProps<{ title: string; description?: string; to: string; link: string; error?: string | null }>()
const emit = defineEmits<{ retry: [] }>()
</script>

<template>
  <Card class="h-full">
    <CardHeader class="flex flex-row items-start justify-between gap-2">
      <div class="min-w-0 space-y-1.5">
        <CardTitle class="text-base">{{ title }}</CardTitle>
        <CardDescription v-if="description">{{ description }}</CardDescription>
      </div>
      <RouterLink :to="to" class="text-muted-foreground flex shrink-0 items-center gap-1 text-sm underline-offset-4 hover:underline">
        {{ link }} <ArrowRightIcon class="size-4" aria-hidden="true" />
      </RouterLink>
    </CardHeader>
    <CardContent class="space-y-4">
      <div v-if="error" class="flex flex-wrap items-center gap-2 text-sm" role="alert">
        <span class="text-destructive">{{ error }}</span>
        <Button size="sm" variant="outline" @click="emit('retry')">Try again</Button>
      </div>
      <slot v-else />
    </CardContent>
  </Card>
</template>
