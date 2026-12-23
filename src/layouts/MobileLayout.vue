<script setup lang="ts">
import { RouterView } from 'vue-router'
import MobileBottomNav from '@/components/layout/MobileBottomNav.vue'
import MobileDrawer from '@/components/layout/MobileDrawer.vue'
import MobileTopBar from '@/components/layout/MobileTopBar.vue'
import SkipLink from '@/components/layout/SkipLink.vue'
import OverdueBanner from '@/components/planning/OverdueBanner.vue'
import ErrorBoundary from '@/components/shared/ErrorBoundary.vue'
import { swipeListeners } from '@/composables/useSwipe'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
// Swipe right anywhere to open the menu (the More button stays).
const openMenu = swipeListeners('right', () => (ui.mobileDrawerOpen = true))
</script>

<template>
  <div
    class="flex h-svh flex-col overflow-hidden"
    @touchstart.passive="openMenu.touchstart"
    @touchend.passive="openMenu.touchend"
    @touchcancel.passive="openMenu.touchcancel"
  >
    <SkipLink />
    <MobileTopBar />
    <!-- Bottom padding keeps content clear of the fixed bottom navigation. -->
    <main
      id="main-content"
      class="min-h-0 flex-1 overflow-x-hidden overflow-y-auto pb-[calc(4rem+var(--safe-bottom))] outline-none"
      tabindex="-1"
    >
      <OverdueBanner />
      <ErrorBoundary>
        <RouterView />
      </ErrorBoundary>
    </main>
    <MobileBottomNav />
    <MobileDrawer />
  </div>
</template>
