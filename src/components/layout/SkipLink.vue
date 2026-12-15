<script setup lang="ts">
/**
 * First focusable element on every page: lets keyboard and screen-reader users
 * jump past the navigation. Focus is moved by script, because a "#main-content"
 * hash would be treated as a navigation by the router.
 */
function skip(): void {
  document.getElementById('main-content')?.focus()
}
</script>

<template>
  <a
    href="#main-content"
    class="bg-background text-foreground ring-ring sr-only z-[100] rounded-md px-4 py-2 text-sm font-medium shadow-lg focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:ring-2"
    data-testid="skip-link"
    @click.prevent="skip"
  >
    Skip to content
  </a>
</template>
