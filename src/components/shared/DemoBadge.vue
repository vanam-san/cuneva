<script setup lang="ts">
import { FlaskConicalIcon } from '@lucide/vue'

defineProps<{ label?: string }>()
</script>

<template>
  <span
    class="border-warning/40 bg-warning/10 text-foreground inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium"
    :title="label ?? 'Simulated data — not connected to a real service'"
  >
    <FlaskConicalIcon class="text-warning size-3" aria-hidden="true" />
    {{ label ?? 'Demo data' }}
  </span>
</template>
