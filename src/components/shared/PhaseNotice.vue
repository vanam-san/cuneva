<script setup lang="ts">
import { ConstructionIcon } from '@lucide/vue'
import type { DeliveryPhase } from '@/types/navigation'

defineProps<{ phase: DeliveryPhase; feature?: string }>()
</script>

<template>
  <div
    role="status"
    class="border-warning/40 bg-warning/10 flex items-start gap-3 rounded-lg border border-dashed px-4 py-3 text-sm"
  >
    <ConstructionIcon class="text-warning mt-0.5 size-4 shrink-0" />
    <p>
      <span class="font-medium">In development — Phase {{ phase }}.</span>{{ " " }}
      <span class="text-muted-foreground">
        {{ feature ?? 'This section' }} is routed and navigable; its interactive implementation lands in
        Phase {{ phase }} of the project plan.
      </span>
    </p>
  </div>
</template>
