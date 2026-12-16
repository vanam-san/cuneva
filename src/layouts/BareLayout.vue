<script setup lang="ts">
import { RouterView } from 'vue-router'
import ErrorBoundary from '@/components/shared/ErrorBoundary.vue'
</script>

<template>
  <!-- Full-screen layout for the setup and unlock screens: no navigation. -->
  <main
    id="main-content"
    class="flex min-h-svh items-center justify-center overflow-x-hidden px-4 py-10 pt-safe pb-safe outline-none"
    tabindex="-1"
  >
    <ErrorBoundary>
      <RouterView />
    </ErrorBoundary>
  </main>
</template>
