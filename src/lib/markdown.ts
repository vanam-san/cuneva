import DOMPurify from 'dompurify'
import MarkdownIt from 'markdown-it'

// Raw HTML is disabled in the parser and the output is sanitised again, so
// pasted Markdown can never inject scripts or event handlers.
const md = new MarkdownIt({ html: false, linkify: true, typographer: true })

export function renderMarkdown(source: string): string {
  return DOMPurify.sanitize(md.render(source), { USE_PROFILES: { html: true } })
}
