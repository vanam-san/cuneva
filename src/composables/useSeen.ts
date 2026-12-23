import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'

/** True once the element has come near the screen; stays true. Lets a long page open quickly on a phone. */
export function useSeen(root: Ref<HTMLElement | undefined>): Ref<boolean> {
  const seen = ref(typeof IntersectionObserver === 'undefined')
  let observer: IntersectionObserver | undefined
  onMounted(() => {
    if (seen.value || !root.value) return
    observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          seen.value = true
          observer?.disconnect()
        }
      },
      { rootMargin: '200px' },
    )
    observer.observe(root.value)
  })
  onBeforeUnmount(() => observer?.disconnect())
  return seen
}
