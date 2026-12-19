<script setup lang="ts">
import { RouterView } from 'vue-router'
import AppSidebar from '@/components/layout/AppSidebar.vue'
import AppTopbar from '@/components/layout/AppTopbar.vue'
import SkipLink from '@/components/layout/SkipLink.vue'
import OverdueBanner from '@/components/planning/OverdueBanner.vue'
import ErrorBoundary from '@/components/shared/ErrorBoundary.vue'
import { SidebarInset, SidebarProvider } from '@/components/ui/sidebar'
import { useAppearanceStore } from '@/stores/appearance'

const appearance = useAppearanceStore()
</script>

<template>
  <SkipLink />
  <SidebarProvider v-model:open="appearance.sidebarOpen" class="h-svh overflow-hidden">
    <AppSidebar />
    <SidebarInset class="min-w-0 overflow-hidden">
      <AppTopbar />
      <div id="main-content" class="scrollbar-thin flex-1 overflow-y-auto outline-none" tabindex="-1">
        <OverdueBanner />
        <ErrorBoundary>
          <RouterView />
        </ErrorBoundary>
      </div>
    </SidebarInset>
  </SidebarProvider>
</template>
