<script setup lang="ts">
import { RouterView } from 'vue-router'
import MobileBottomNav from '@/components/layout/MobileBottomNav.vue'
import MobileDrawer from '@/components/layout/MobileDrawer.vue'
import MobileTopBar from '@/components/layout/MobileTopBar.vue'
import SkipLink from '@/components/layout/SkipLink.vue'
import OverdueBanner from '@/components/planning/OverdueBanner.vue'
import ErrorBoundary from '@/components/shared/ErrorBoundary.vue'
</script>

<template>
  <div class="flex h-svh flex-col overflow-hidden">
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
