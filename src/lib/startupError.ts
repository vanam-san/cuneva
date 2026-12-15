/**
 * Fallback screen for errors before the app has mounted. It uses only plain DOM
 * APIs and inline styles, so it still works when the theme, stylesheet or a
 * store failed. The message is set with textContent, never parsed as HTML.
 */
export function renderStartupError(root: HTMLElement, error: unknown, reload: () => void = () => location.reload()): void {
  const message = error instanceof Error ? error.message : String(error)

  const box = document.createElement('div')
  box.setAttribute('role', 'alert')
  box.dataset.testid = 'startup-error'
  box.style.cssText =
    'display:grid;place-content:center;gap:12px;min-height:100dvh;margin:0;padding:24px;box-sizing:border-box;text-align:center;font:14px/1.5 system-ui,sans-serif'

  const title = document.createElement('h1')
  title.textContent = 'The app could not start'
  title.style.cssText = 'margin:0;font-size:18px;font-weight:600'

  const detail = document.createElement('p')
  detail.textContent = message
  detail.style.cssText = 'margin:0;max-width:36rem;opacity:0.75;overflow-wrap:anywhere'

  const button = document.createElement('button')
  button.type = 'button'
  button.textContent = 'Reload'
  button.style.cssText = 'justify-self:center;padding:8px 16px;border:1px solid currentColor;border-radius:8px;background:transparent;color:inherit;font:inherit;cursor:pointer'
  button.addEventListener('click', () => reload())

  box.append(title, detail, button)
  root.replaceChildren(box)
  button.focus()
}
