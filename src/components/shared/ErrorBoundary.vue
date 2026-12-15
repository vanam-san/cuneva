<script setup lang="ts">
import { onErrorCaptured, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import { errorMessage } from '@/services/db'
import { isRenderError, reportError } from '@/services/errors'

/**
 * Wraps the routed page. When the page fails to set up or render, it shows an
 * error card in its place, while the sidebar, top bar and navigation keep
 * working. Errors from event handlers and watchers leave the page in place and
 * are reported as a toast by the global handler. The card clears when the
 * route changes; "Try again" mounts the page afresh.
 */
const route = useRoute()
const error = ref<string | null>(null)

onErrorCaptured((err, _instance, info) => {
  if (!isRenderError(info)) return true // let the global handler report it
  error.value = errorMessage(err)
  reportError(err, `Page ${route.fullPath} failed (${info})`)
  return false
})

watch(
  () => route.fullPath,
  () => (error.value = null),
)
</script>

<template>
  <LoadErrorState v-if="error" :message="error" @retry="error = null" />
  <slot v-else />
</template>
