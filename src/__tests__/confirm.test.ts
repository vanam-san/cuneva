import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { defineComponent, h } from 'vue'
import ConfirmDialog from '@/components/shared/ConfirmDialog.vue'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { confirmState, settleConfirm } from '@/composables/useConfirm'

/** The `z-*` layer of an element's Tailwind classes, as a number. */
function layer(el: Element | null): number {
  const match = el?.className.toString().match(/(?:^|\s)z-(?:\[(\d+)\]|(\d+))(?:\s|$)/)
  expect(match, `no z-index class on ${el?.outerHTML.slice(0, 80)}`).toBeTruthy()
  return Number(match![1] ?? match![2])
}

const slot = (name: string) => document.body.querySelector(`[data-slot="${name}"]`)

let host: VueWrapper | null = null

beforeEach(() => setActivePinia(createPinia()))
afterEach(async () => {
  host?.unmount()
  host = null
  settleConfirm(false)
  await flushPromises()
  document.body.innerHTML = ''
})

describe('confirmation over an open dialog', () => {
  it('is drawn above the dialog it was asked from', async () => {
    // As in App.vue: the shared ConfirmDialog is mounted before any page opens a dialog, so its
    // teleport sits earlier in <body> and only the z-index can put it on top.
    const Host = defineComponent(() => () => [
      h(ConfirmDialog),
      h(Dialog, { open: true }, () => h(DialogContent, () => h(DialogTitle, () => 'Edit transaction'))),
    ])
    host = mount(Host, { attachTo: document.body })
    await flushPromises()

    Object.assign(confirmState, { open: true, title: 'Delete this transaction?', confirmLabel: 'Delete', cancelLabel: 'Cancel' })
    await flushPromises()

    const confirm = slot('alert-dialog-content')
    const dialog = slot('dialog-content')
    expect(confirm?.textContent).toContain('Delete this transaction?')
    expect(dialog).toBeTruthy()

    const dialogTop = Math.max(layer(slot('dialog-overlay')), layer(dialog))
    expect(layer(slot('alert-dialog-overlay'))).toBeGreaterThan(dialogTop)
    expect(layer(confirm)).toBeGreaterThan(dialogTop)
  })
})
