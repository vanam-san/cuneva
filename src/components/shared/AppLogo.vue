<script setup lang="ts">
defineProps<{ size?: number }>()
</script>

<template>
  <svg
    :width="size ?? 28"
    :height="size ?? 28"
    viewBox="0 0 1024 1024"
    aria-hidden="true"
    class="shrink-0"
  >
    <defs>
      <linearGradient id="uitemplate-logo" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#6366f1" />
        <stop offset="1" stop-color="#0ea5e9" />
      </linearGradient>
    </defs>
    <rect x="64" y="64" width="896" height="896" rx="208" fill="url(#uitemplate-logo)" />
    <rect x="232" y="232" width="248" height="248" rx="56" fill="#fff" />
    <rect x="544" y="232" width="248" height="248" rx="56" fill="#fff" fill-opacity=".55" />
    <rect x="232" y="544" width="248" height="248" rx="56" fill="#fff" fill-opacity=".55" />
    <circle cx="668" cy="668" r="124" fill="#fff" />
  </svg>
</template>
