import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import MobileDrawer from '@/components/layout/MobileDrawer.vue'
import { swipeDirection, swipeListeners } from '@/composables/useSwipe'
import { buildRoutes } from '@/router/routes'
import { useUiStore } from '@/stores/ui'

function touch(target: Element, type: string, x: number, at: number, fingers = 1) {
  const e = new Event(type, { bubbles: true })
  const point = { clientX: x, clientY: 0 }
  Object.defineProperties(e, {
    touches: { value: type === 'touchstart' ? Array(fingers).fill(point) : [] },
    changedTouches: { value: [point] },
    timeStamp: { value: at },
  })
  target.dispatchEvent(e)
}

describe('swipeDirection', () => {
  it('needs a quick, long and mostly horizontal movement', () => {
    expect(swipeDirection(90, 10, 200)).toBe('right')
    expect(swipeDirection(-90, 10, 200)).toBe('left')
    expect(swipeDirection(40, 0, 200)).toBeNull() // short
    expect(swipeDirection(90, 60, 200)).toBeNull() // scrolling at an angle
    expect(swipeDirection(0, 300, 200)).toBeNull() // scrolling
    expect(swipeDirection(90, 0, 900)).toBeNull() // reading values along a chart
  })
})

describe('swipeListeners', () => {
  afterEach(() => (document.body.innerHTML = ''))

  const done = vi.fn()
  function area() {
    done.mockClear()
    const Area = defineComponent(() => () =>
      h('div', { id: 'area' }, [h('p', { id: 'text' }, 'x'), h('input'), h('div', { id: 'wide', style: 'overflow-x: auto' }, [h('i')]), h('div', { role: 'slider' })]),
    )
    const w = mount(Area, { attachTo: document.body })
    const root = w.element as HTMLElement
    for (const [name, fn] of Object.entries(swipeListeners('right', done))) root.addEventListener(name, fn as EventListener)
    return root
  }
  function swipe(target: Element, to = 200, fingers = 1) {
    touch(target, 'touchstart', 100, 0, fingers)
    touch(target, 'touchend', to, 150)
  }

  it('reports a swipe in its own direction only', () => {
    const root = area()
    swipe(root.querySelector('#text')!)
    expect(done).toHaveBeenCalledTimes(1)
    swipe(root.querySelector('#text')!, 0)
    expect(done).toHaveBeenCalledTimes(1)
  })

  it('leaves fields, sliders, sideways scrollers and two fingers alone', () => {
    const root = area()
    const wide = root.querySelector('#wide')!
    Object.defineProperties(wide, { scrollWidth: { value: 900 }, clientWidth: { value: 300 } })
    swipe(root.querySelector('input')!)
    swipe(root.querySelector('[role="slider"]')!)
    swipe(wide.firstElementChild!)
    swipe(root.querySelector('#text')!, 200, 2)
    expect(done).not.toHaveBeenCalled()
  })

  it('stops when Android takes the touch for Back', () => {
    const text = area().querySelector('#text')!
    touch(text, 'touchstart', 100, 0)
    touch(text, 'touchcancel', 150, 50)
    touch(text, 'touchend', 200, 150)
    expect(done).not.toHaveBeenCalled()
  })

  it('does nothing while a dialog is open', () => {
    const root = area()
    document.body.insertAdjacentHTML('beforeend', '<div role="dialog" data-state="open"></div>')
    swipe(root.querySelector('#text')!)
    expect(done).not.toHaveBeenCalled()
  })
})

describe('the menu', () => {
  it('closes on a swipe left that starts beside it, on the dimmed page', async () => {
    setActivePinia(createPinia())
    const router = createRouter({ history: createMemoryHistory(), routes: buildRoutes() })
    const w = mount(MobileDrawer, { global: { plugins: [router] }, attachTo: document.body })
    const ui = useUiStore()
    ui.mobileDrawerOpen = true
    await flushPromises()
    const overlay = document.querySelector('[data-slot="sheet-overlay"]')!
    touch(overlay, 'touchstart', 300, 0)
    touch(overlay, 'touchend', 400, 150)
    expect(ui.mobileDrawerOpen).toBe(true)
    touch(overlay, 'touchstart', 300, 1000)
    touch(overlay, 'touchend', 100, 1150)
    expect(ui.mobileDrawerOpen).toBe(false)
    w.unmount()
  })
})
