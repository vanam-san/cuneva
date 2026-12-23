import { hasOpenOverlay } from '@/composables/useBackDismiss'

/**
 * Sideways swipes for the menu. Only a quick, mostly horizontal finger movement counts, so
 * scrolling and a slow drag along a chart stay what they are. Android keeps the very edge of the
 * screen for its Back gesture and then cancels the touch, which ends the swipe here too.
 */
export const SWIPE_DISTANCE = 60
export const SWIPE_TIME_MS = 400

export function swipeDirection(dx: number, dy: number, ms: number): 'left' | 'right' | null {
  if (ms > SWIPE_TIME_MS || Math.abs(dx) < SWIPE_DISTANCE || Math.abs(dx) < Math.abs(dy) * 2) return null
  return dx > 0 ? 'right' : 'left'
}

const OWN_GESTURE = 'input, textarea, select, [contenteditable="true"], [role="slider"]'

/** The touch started on something that uses sideways movement itself. */
export function ownsSideways(target: EventTarget | null, root: Element): boolean {
  if (!(target instanceof Element)) return false
  if (target.closest(OWN_GESTURE)) return true
  for (let el: Element | null = target; el && el !== root; el = el.parentElement) {
    if (el.scrollWidth > el.clientWidth && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true
  }
  return false
}

/** Touch listeners, to be bound as passive ones so they never hold up scrolling: calls `done` when a swipe in `direction` ends. */
export function swipeListeners(direction: 'left' | 'right', done: () => void, options: { ignoreOverlays?: boolean } = {}) {
  let start: { x: number; y: number; at: number } | null = null
  return {
    touchstart(e: TouchEvent) {
      start = null
      const touch = e.touches[0]
      if (e.touches.length !== 1 || !touch) return
      if (!options.ignoreOverlays && hasOpenOverlay()) return
      if (ownsSideways(e.target, e.currentTarget as Element)) return
      start = { x: touch.clientX, y: touch.clientY, at: e.timeStamp }
    },
    touchend(e: TouchEvent) {
      const from = start
      start = null
      const touch = e.changedTouches[0]
      if (!from || !touch) return
      if (window.getSelection()?.toString()) return
      if (swipeDirection(touch.clientX - from.x, touch.clientY - from.y, e.timeStamp - from.at) === direction) done()
    },
    touchcancel() {
      start = null
    },
  }
}
