import { createRng } from '@/lib/random'

export interface FsNode {
  id: string
  parentId: string | null
  name: string
  kind: 'folder' | 'file'
  size: number
  /** ISO timestamp */
  modified: string
  /** Inline text content for small demo files (previewable). */
  text?: string
}

export type SortKey = 'name' | 'size' | 'modified'
export const ROOT_ID = 'root'

const TREE: Record<string, string[]> = {
  Documents: ['Q3 report.pdf', 'Roadmap.md', 'Budget 2026.xlsx', 'Notes.txt'],
  Images: ['Logo.svg', 'Screenshot 01.png', 'Team photo.jpg'],
  Projects: ['tauri.conf.json', 'README.md', 'main.rs'],
  Downloads: ['installer.msi', 'dataset.csv'],
}

const TEXT: Record<string, string> = {
  'Roadmap.md': '# Roadmap\n\n- Phase 3: native APIs\n- Phase 4: mobile builds\n',
  'Notes.txt': 'Remember to rotate the signing keys.\n',
  'README.md': '# Demo project\n\nThis file lives in the in-memory demo file system.\n',
  'tauri.conf.json': '{\n  "productName": "Demo"\n}\n',
  'main.rs': 'fn main() {\n    println!("Hello from the demo FS");\n}\n',
  'dataset.csv': 'id,name\n1,Ada\n2,Linus\n',
}

export function demoFileSystem(now = new Date()): FsNode[] {
  const rng = createRng(4040)
  const at = () => new Date(now.getTime() - rng.int(1, 90 * 24) * 3_600_000).toISOString()
  const nodes: FsNode[] = [{ id: ROOT_ID, parentId: null, name: 'Home', kind: 'folder', size: 0, modified: at() }]
  for (const [folder, files] of Object.entries(TREE)) {
    const fid = `d-${folder.toLowerCase()}`
    nodes.push({ id: fid, parentId: ROOT_ID, name: folder, kind: 'folder', size: 0, modified: at() })
    files.forEach((name, i) => {
      const text = TEXT[name]
      nodes.push({ id: `${fid}-${i}`, parentId: fid, name, kind: 'file', size: text ? new Blob([text]).size : rng.int(4, 9000) * 1024, modified: at(), text })
    })
  }
  nodes.push({ id: 'd-archive', parentId: 'd-documents', name: 'Archive', kind: 'folder', size: 0, modified: at() })
  return nodes
}

export const childrenOf = (nodes: FsNode[], parentId: string) => nodes.filter((n) => n.parentId === parentId)

export function pathOf(nodes: FsNode[], id: string): FsNode[] {
  const path: FsNode[] = []
  let current = nodes.find((n) => n.id === id)
  while (current) {
    path.unshift(current)
    current = current.parentId ? nodes.find((n) => n.id === current!.parentId) : undefined
  }
  return path
}

/** Folders first, then by key. */
export function sortNodes(list: FsNode[], key: SortKey, desc = false): FsNode[] {
  const dir = desc ? -1 : 1
  return [...list].sort((a, b) => {
    if (a.kind !== b.kind) return a.kind === 'folder' ? -1 : 1
    const cmp = key === 'name' ? a.name.localeCompare(b.name, undefined, { numeric: true }) : key === 'size' ? a.size - b.size : a.modified.localeCompare(b.modified)
    return cmp * dir
  })
}

export function folderSize(nodes: FsNode[], id: string): number {
  return childrenOf(nodes, id).reduce((sum, n) => sum + (n.kind === 'folder' ? folderSize(nodes, n.id) : n.size), 0)
}

/** Remove a node and all its descendants. */
export function removeNode(nodes: FsNode[], id: string): FsNode[] {
  const doomed = new Set([id])
  let grew = true
  while (grew) {
    grew = false
    for (const n of nodes) {
      if (n.parentId && doomed.has(n.parentId) && !doomed.has(n.id)) {
        doomed.add(n.id)
        grew = true
      }
    }
  }
  return nodes.filter((n) => !doomed.has(n.id))
}

/** Returns an error message, or null when the name is valid and unique within the folder. */
export function validateName(nodes: FsNode[], parentId: string, name: string, selfId?: string): string | null {
  const trimmed = name.trim()
  if (!trimmed) return 'Name cannot be empty'
  if (/[\\/:*?"<>|]/.test(trimmed)) return 'Name contains invalid characters'
  if (trimmed === '.' || trimmed === '..') return 'Reserved name'
  if (childrenOf(nodes, parentId).some((n) => n.id !== selfId && n.name.toLowerCase() === trimmed.toLowerCase())) return 'An item with that name already exists'
  return null
}

export function isFileSystem(raw: unknown): raw is FsNode[] {
  return Array.isArray(raw) && raw.some((n) => n?.id === ROOT_ID) && raw.every((n) => n && typeof n.id === 'string' && (n.kind === 'folder' || n.kind === 'file'))
}
