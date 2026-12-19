<script setup lang="ts">
import { type Component, defineAsyncComponent, defineComponent, h } from 'vue'
import { useRoute } from 'vue-router'
import 'vue-sonner/style.css'
import CommandPalette from '@/components/layout/CommandPalette.vue'
import ConfirmDialog from '@/components/shared/ConfirmDialog.vue'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { useAppLock } from '@/composables/useAppLock'
import { useBackupDuties } from '@/composables/useBackupDuties'
import { useScheduleDuties } from '@/composables/useScheduleDuties'
import { useBackDismiss } from '@/composables/useBackDismiss'
import { useAdaptiveLayout } from '@/composables/usePlatform'
import { errorMessage } from '@/services/db'
import { isChunkLoadError, reloadOnceForChunkError, reportError } from '@/services/errors'
import { useAppearanceStore } from '@/stores/appearance'

// Instantiating the store applies the persisted theme immediately.
const appearance = useAppearanceStore()
const { layout } = useAdaptiveLayout()
const route = useRoute()
// Android back button: close overlays, then go back, then leave the app.
useBackDismiss()
// App lock: route to setup or unlock, idle lock, background lock.
useAppLock()
// Daily automatic backup after unlocking, the export reminder, the message after a restore.
useBackupDuties()
// Auto-post after unlocking, and the local alerts for bills and overdue items.
useScheduleDuties()

// If a layout chunk cannot be loaded: retry once, then reload once per version
// (stale files after an update), then show a fallback with a Reload button.
const LayoutLoadError = defineComponent({
  props: { error: { type: null, default: null } },
  setup: (props) => () =>
    h(LoadErrorState, {
      title: 'The app layout failed to load',
      message: props.error ? errorMessage(props.error) : null,
      retryLabel: 'Reload',
      homeLink: false,
      onRetry: () => location.reload(),
    }),
})

function asyncLayout(loader: () => Promise<Component>) {
  return defineAsyncComponent({
    loader,
    errorComponent: LayoutLoadError,
    onError(error, retry, fail, attempts) {
      if (attempts <= 1) return retry()
      if (isChunkLoadError(error) && reloadOnceForChunkError()) return
      reportError(error, 'Loading the app layout failed')
      fail()
    },
  })
}

const DesktopLayout = asyncLayout(() => import('@/layouts/DesktopLayout.vue'))
const MobileLayout = asyncLayout(() => import('@/layouts/MobileLayout.vue'))
const BareLayout = asyncLayout(() => import('@/layouts/BareLayout.vue'))
</script>

<template>
  <TooltipProvider :delay-duration="300">
    <BareLayout v-if="route.meta.layout === 'bare'" />
    <MobileLayout v-else-if="layout === 'mobile'" />
    <DesktopLayout v-else />
    <CommandPalette />
    <ConfirmDialog />
    <Toaster
      :theme="appearance.isDark ? 'dark' : 'light'"
      :position="layout === 'mobile' ? 'top-center' : 'bottom-right'"
      rich-colors
      close-button
    />
  </TooltipProvider>
</template>
