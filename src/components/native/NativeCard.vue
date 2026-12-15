<script setup lang="ts">
import { computed, type Component } from 'vue'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { unsupportedReason, type Support } from '@/services/native'

const props = defineProps<{
  title: string
  description: string
  icon: Component
  support: Support
  /** Render the content even where the native API is unavailable (it has its own fallback). */
  fallback?: boolean
}>()

const reason = computed(() => unsupportedReason(props.support))
</script>

<template>
  <Card class="flex flex-col">
    <CardHeader class="flex flex-row items-start gap-3 space-y-0">
      <div class="bg-primary/10 text-primary grid size-9 shrink-0 place-items-center rounded-lg">
        <component :is="icon" class="size-4" />
      </div>
      <div class="min-w-0 flex-1">
        <CardTitle class="flex flex-wrap items-center gap-2 text-base">
          {{ title }}
          <Badge :variant="support === 'desktop' ? 'outline' : 'secondary'" class="font-normal">
            {{ support === 'desktop' ? 'Desktop only' : 'Desktop + Android' }}
          </Badge>
        </CardTitle>
        <CardDescription>{{ description }}</CardDescription>
      </div>
    </CardHeader>
    <CardContent class="flex-1 space-y-3">
      <p v-if="reason" role="status" class="text-muted-foreground rounded-lg border border-dashed p-3 text-sm">
        The native version {{ reason }}.<template v-if="fallback"> Showing the browser fallback.</template>
      </p>
      <slot v-if="!reason || fallback" />
    </CardContent>
  </Card>
</template>
