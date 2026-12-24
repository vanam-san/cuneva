/**
 * Copies the repository's own documents into the site, so each has one source. Runs before
 * `dev`, `check` and `build`; the output is git-ignored. Edit the source files, not the copies.
 */
import { mkdir } from 'node:fs/promises'
import { dirname, join, posix } from 'node:path'

const REPO = 'https://github.com/vanam-san/cuneva'
const BASE = '/cuneva'
const root = join(import.meta.dir, '../..')
const out = join(import.meta.dir, '../src/content/docs')

interface Page {
  source: string
  slug: string
  description: string
}

const PAGES: Page[] = [
  { source: 'PRIVACY.md', slug: 'privacy', description: 'What Cuneva stores, what leaves your device and which permissions it uses.' },
  { source: 'CHANGELOG.md', slug: 'changelog', description: 'What changed in each version of Cuneva.' },
  { source: 'docs/development.md', slug: 'developers/development', description: 'Commands, Android builds, this website, versioning and releases.' },
  { source: 'docs/architecture.md', slug: 'developers/architecture', description: 'The main parts of Cuneva and how they work together.' },
  { source: 'docs/tech-stack.md', slug: 'developers/tech-stack', description: 'Tools, libraries and versions.' },
]

const slugOf = new Map(PAGES.map((p) => [p.source, p.slug]))

/** A link relative to `source` becomes a page of this site, or the file on GitHub. */
function rewriteLink(source: string, href: string): string {
  if (/^([a-z]+:|#|\/)/i.test(href)) return href
  const [path = '', anchor] = href.split('#')
  const target = posix.normalize(posix.join(posix.dirname(source), path))
  const slug = slugOf.get(target)
  const url = slug ? `${BASE}/${slug}/` : `${REPO}/blob/master/${target}`
  return anchor ? `${url}#${anchor}` : url
}

const escapeHtml = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')

export function convert(page: Page, text: string): string {
  const heading = /^# (.+)\n/.exec(text)
  if (!heading) throw new Error(`${page.source} must start with a "# " heading`)
  // Code blocks are left alone, except Mermaid diagrams, which Head.astro draws in the browser.
  const body = text
    .slice(heading[0].length)
    .split(/(^ *```[\s\S]*?^ *```$)/m)
    .map((part, i) => {
      if (i % 2 === 0) return part.replace(/\]\(([^)\s]+)\)/g, (_, href: string) => `](${rewriteLink(page.source, href)})`)
      const diagram = /^```mermaid\n([\s\S]*?)^```$/m.exec(part)
      return diagram ? `<pre class="mermaid">\n${escapeHtml(diagram[1]!)}</pre>` : part
    })
    .join('')
  const frontmatter = [
    `title: ${JSON.stringify(heading[1])}`,
    `description: ${JSON.stringify(page.description)}`,
    `editUrl: ${REPO}/edit/master/${page.source}`,
    ...(page.slug === 'changelog' ? ['tableOfContents: { maxHeadingLevel: 2 }'] : []),
  ]
  return `---\n${frontmatter.join('\n')}\n---\n${body}`
}

if (import.meta.main) {
  for (const page of PAGES) {
    const text = (await Bun.file(join(root, page.source)).text()).replaceAll('\r\n', '\n')
    const target = join(out, `${page.slug}.md`)
    await mkdir(dirname(target), { recursive: true })
    await Bun.write(target, convert(page, text))
  }
  console.log(`Copied ${PAGES.length} documents into the site.`)
}
