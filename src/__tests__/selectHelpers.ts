import { flushPromises } from '@vue/test-utils'

/** The field of a `NativeSelect`, found by its id. */
export function selectField(id: string): HTMLButtonElement | null {
  return document.getElementById(id) as HTMLButtonElement | null
}

/** The option labels of an open `NativeSelect` list. */
export function openOptions(): HTMLElement[] {
  return [...document.body.querySelectorAll<HTMLElement>('[role="option"]')]
}

/** Opens a `NativeSelect` by its id and picks the option whose text is `label`, as a keyboard user would. */
export async function chooseOption(id: string, label: string): Promise<void> {
  const field = selectField(id)
  if (!field) throw new Error(`No select field #${id}`)
  field.focus()
  field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  await flushPromises()
  const option = openOptions().find((o) => o.textContent?.trim() === label)
  if (!option) throw new Error(`No option "${label}" in #${id}: ${openOptions().map((o) => o.textContent?.trim()).join(', ')}`)
  option.focus()
  option.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  await flushPromises()
}
