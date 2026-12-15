import { defineStore } from 'pinia'
import { ref } from 'vue'

/** Transient UI state shared between layout components. Not persisted. */
export const useUiStore = defineStore('ui', () => {
  const commandPaletteOpen = ref(false)
  const mobileDrawerOpen = ref(false)
  return { commandPaletteOpen, mobileDrawerOpen }
})
