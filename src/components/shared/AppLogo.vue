<script setup lang="ts">
defineProps<{ size?: number }>()
</script>

<template>
  <!-- Same artwork as src-tauri/app-icon.svg: a clay tablet with wedge rows. -->
  <svg
    :width="size ?? 28"
    :height="size ?? 28"
    viewBox="0 0 1024 1024"
    aria-hidden="true"
    class="shrink-0"
  >
    <rect x="64" y="64" width="896" height="896" rx="208" fill="#0f766e" />
    <rect x="260" y="200" width="504" height="624" rx="72" fill="#fde7c8" />
    <g fill="#9a3412">
      <path d="M330 320 L405 352 L580 357 L580 375 L405 380 L330 412 Z" />
      <path d="M620 330 L676 366 L676 386 L620 400 Z" />
      <path d="M330 470 L405 502 L540 507 L540 525 L405 530 L330 562 Z" />
      <path d="M580 480 L636 516 L636 536 L580 550 Z" />
      <path d="M330 620 L405 652 L640 657 L640 675 L405 680 L330 712 Z" />
    </g>
  </svg>
</template>
