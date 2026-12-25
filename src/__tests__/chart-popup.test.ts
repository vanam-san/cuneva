import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import EChart from '@/components/charts/EChart.vue'

const actions = vi.fn()
const hides = () => actions.mock.calls.filter(([a]) => a.type === 'hideTip').length
vi.mock('vue-echarts', () => ({
  default: defineComponent({
    name: 'VChart',
    setup(_, { expose }) {
      expose({ dispatchAction: actions })
      return () => h('canvas')
    },
  }),
}))

const theme = { palette: ['#000'], text: '#000', muted: '#666', border: '#ccc', background: '#fff', primary: '#00f' }

/** jsdom has no PointerEvent with a pointer type. */
function pointer(target: EventTarget, type: string, pointerType: string) {
  target.dispatchEvent(Object.assign(new Event(type, { bubbles: true }), { pointerType }))
}

describe('chart popup', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    actions.mockClear()
  })
  afterEach(() => {
    vi.useRealTimers()
    document.body.innerHTML = ''
  })
  const open = () => {
    const w = mount(EChart, { props: { option: {}, theme: theme as never, label: 'Spending' }, attachTo: document.body })
    return { w, canvas: w.find('canvas').element }
  }

  it('closes on a tap outside the chart, not on one inside', () => {
    const { w, canvas } = open()
    pointer(canvas, 'pointerdown', 'touch')
    pointer(canvas, 'pointerdown', 'touch')
    expect(actions).not.toHaveBeenCalled()
    pointer(document.body, 'pointerdown', 'touch')
    expect(hides()).toBe(1)
    pointer(document.body, 'pointerdown', 'touch')
    expect(hides()).toBe(1)
    w.unmount()
  })

  it('closes when the page scrolls', () => {
    const { w, canvas } = open()
    pointer(canvas, 'pointerdown', 'touch')
    document.body.dispatchEvent(new Event('scroll'))
    expect(hides()).toBe(1)
    w.unmount()
  })

  it('closes after a swipe on the chart that scrolled the page', () => {
    const { w, canvas } = open()
    pointer(canvas, 'pointerdown', 'touch')
    document.body.dispatchEvent(new Event('scroll'))
    expect(hides()).toBe(1)
    // The chart still gets the finger's moves, and opens its popup again.
    canvas.dispatchEvent(new Event('touchmove', { bubbles: true }))
    canvas.dispatchEvent(new Event('touchend', { bubbles: true }))
    expect(hides()).toBe(2)
    // A plain tap afterwards keeps its popup.
    pointer(canvas, 'pointerdown', 'touch')
    canvas.dispatchEvent(new Event('touchend', { bubbles: true }))
    expect(hides()).toBe(2)
    w.unmount()
  })

  it('closes by itself on a touch screen, and stays while a mouse is over it', () => {
    const { w, canvas } = open()
    pointer(canvas, 'pointerdown', 'touch')
    vi.advanceTimersByTime(3000)
    pointer(canvas, 'pointerdown', 'touch')
    vi.advanceTimersByTime(3000)
    expect(actions).not.toHaveBeenCalled()
    vi.advanceTimersByTime(1100)
    expect(hides()).toBe(1)
    pointer(canvas, 'pointermove', 'mouse')
    vi.advanceTimersByTime(60_000)
    expect(hides()).toBe(1)
    w.unmount()
  })

  it('keeps the popup under the bars and menus of the app', () => {
    const { w } = open()
    expect(w.classes()).toContain('isolate')
    w.unmount()
  })
})
