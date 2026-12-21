/* eslint-disable vue/one-component-per-file -- each test mounts its own small host component. */
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import PayeeInput from '@/components/ledger/PayeeInput.vue'
import { NativeSelect, NativeSelectOptGroup, NativeSelectOption } from '@/components/ui/native-select'
import { chooseOption, openOptions, selectField } from './selectHelpers'

afterEach(() => {
  document.body.innerHTML = ''
})

describe('NativeSelect (in-app list)', () => {
  function mountSelect(initial: string | number) {
    const value = ref<string | number>(initial)
    const changes: unknown[] = []
    const wrapper = mount(
      defineComponent({
        setup: () => () =>
          h(
            NativeSelect,
            {
              id: 'pick',
              modelValue: value.value,
              'onUpdate:modelValue': (v: string | number) => (value.value = v),
              onChange: (v: unknown) => changes.push(v),
            },
            () => [
              h(NativeSelectOption, { value: '' }, () => 'All accounts'),
              h(NativeSelectOptGroup, { label: 'Cash' }, () => [
                h(NativeSelectOption, { value: 'wallet' }, () => 'Wallet'),
                h(NativeSelectOption, { value: 7 }, () => 'Seven'),
              ]),
            ],
          ),
      }),
      { attachTo: document.body },
    )
    return { value, changes, wrapper }
  }

  it('draws a field, not a system <select>, showing the chosen option', async () => {
    const { wrapper } = mountSelect('wallet')
    await flushPromises()
    expect(document.querySelector('select#pick')).toBeNull()
    expect(selectField('pick')!.getAttribute('role')).toBe('combobox')
    expect(selectField('pick')!.textContent).toContain('Wallet')
    wrapper.unmount()
  })

  it('opens a list with group labels and gives back the chosen value', async () => {
    const { value, changes, wrapper } = mountSelect('')
    await flushPromises()
    expect(selectField('pick')!.textContent).toContain('All accounts')
    await chooseOption('pick', 'Seven')
    expect(value.value).toBe(7)
    expect(changes).toEqual([7])
    wrapper.unmount()
  })

  it('keeps the empty string for an "all" or "none" choice', async () => {
    const { value, wrapper } = mountSelect('wallet')
    await flushPromises()
    selectField('pick')!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    await flushPromises()
    expect(document.body.textContent).toContain('Cash')
    expect(openOptions().map((o) => o.textContent?.trim())).toEqual(['All accounts', 'Wallet', 'Seven'])
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    await flushPromises()
    await chooseOption('pick', 'All accounts')
    expect(value.value).toBe('')
    wrapper.unmount()
  })
})

describe('PayeeInput', () => {
  const payees = ['Supermarket Fresh', 'Subway', 'Big Super Store', 'Uber']

  function mountInput(initial = '') {
    const value = ref(initial)
    const wrapper = mount(
      defineComponent({
        setup: () => () =>
          h(PayeeInput, {
            id: 'payee',
            modelValue: value.value,
            suggestions: payees,
            'onUpdate:modelValue': (v: string) => (value.value = v),
          }),
      }),
      { attachTo: document.body },
    )
    const input = () => wrapper.find('input#payee')
    const list = () => wrapper.find('[role="listbox"]')
    const options = () => wrapper.findAll('[role="option"]').map((o) => o.text())
    return { value, wrapper, input, list, options }
  }

  it('lists matches under the field, names that start with the text first', async () => {
    const { wrapper, input, list, options } = mountInput()
    expect(input().attributes('list')).toBeUndefined()
    expect(wrapper.find('datalist').exists()).toBe(false)
    await input().setValue('su')
    expect(list().isVisible()).toBe(true)
    expect(input().attributes('aria-expanded')).toBe('true')
    expect(options()).toEqual(['Supermarket Fresh', 'Subway', 'Big Super Store'])
    wrapper.unmount()
  })

  it('fills the field when a suggestion is tapped, and closes the list', async () => {
    const { value, wrapper, input, list } = mountInput()
    await input().setValue('sub')
    await wrapper.find('[role="option"]').trigger('click')
    expect(value.value).toBe('Subway')
    await nextTick()
    expect(list().isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('works from the keyboard: arrows to move, Enter to pick, Escape to close', async () => {
    const { value, wrapper, input, list } = mountInput()
    await input().setValue('su')
    await input().trigger('keydown', { key: 'ArrowDown' })
    await input().trigger('keydown', { key: 'ArrowDown' })
    expect(input().attributes('aria-activedescendant')).toBe(wrapper.findAll('[role="option"]')[1]!.attributes('id'))
    await input().trigger('keydown', { key: 'Enter' })
    expect(value.value).toBe('Subway')
    await input().setValue('u')
    expect(list().isVisible()).toBe(true)
    await input().trigger('keydown', { key: 'Escape' })
    expect(list().isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('keeps a new name and hides the list when nothing else matches', async () => {
    const { value, wrapper, input, list } = mountInput()
    await input().setValue('Corner Shop')
    expect(value.value).toBe('Corner Shop')
    expect(list().isVisible()).toBe(false)
    await input().setValue('uber')
    expect(list().isVisible()).toBe(false)
    wrapper.unmount()
  })

  it('shortens the list to end above the on-screen keyboard', async () => {
    // The keyboard leaves 150px visible; the field sits at the top (happy-dom has no layout).
    const viewport = Object.assign(new EventTarget(), { height: 150, offsetTop: 0 })
    const original = Object.getOwnPropertyDescriptor(window, 'visualViewport')
    Object.defineProperty(window, 'visualViewport', { configurable: true, value: viewport })
    try {
      const { wrapper, input, list } = mountInput()
      await input().setValue('su')
      await nextTick()
      await nextTick()
      expect(list().attributes('style')).toContain('max-height: 138px')
      viewport.height = 600
      viewport.dispatchEvent(new Event('resize'))
      await nextTick()
      await nextTick()
      expect(list().attributes('style')).toContain('max-height: 192px')
      expect(list().attributes('data-side')).toBe('bottom')
      wrapper.unmount()
    } finally {
      if (original) Object.defineProperty(window, 'visualViewport', original)
      else delete (window as { visualViewport?: unknown }).visualViewport
    }
  })

  it('opens above the field when the keyboard leaves no room under it', async () => {
    // A field low in the dialog: 400px from the top, 64px above the keyboard.
    const viewport = Object.assign(new EventTarget(), { height: 500, offsetTop: 0 })
    const original = Object.getOwnPropertyDescriptor(window, 'visualViewport')
    Object.defineProperty(window, 'visualViewport', { configurable: true, value: viewport })
    try {
      const { wrapper, input, list } = mountInput()
      input().element.getBoundingClientRect = () => ({ top: 400, bottom: 436, left: 0, right: 300, width: 300, height: 36, x: 0, y: 400 }) as DOMRect
      Object.defineProperty(list().element, 'scrollHeight', { configurable: true, value: 300 })
      await input().setValue('su')
      await nextTick()
      await nextTick()
      expect(list().attributes('data-side')).toBe('top')
      expect(list().classes()).toContain('bottom-full')
      expect(list().attributes('style')).toContain('max-height: 192px')
      wrapper.unmount()
    } finally {
      if (original) Object.defineProperty(window, 'visualViewport', original)
      else delete (window as { visualViewport?: unknown }).visualViewport
    }
  })
})
