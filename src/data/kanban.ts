import { createRng } from '@/lib/random'
import { demoPerson } from './dashboard'

export type Priority = 'low' | 'medium' | 'high' | 'urgent'
export const PRIORITIES: Priority[] = ['low', 'medium', 'high', 'urgent']

export interface KanbanTask {
  id: string
  title: string
  description?: string
  priority: Priority
  /** YYYY-MM-DD */
  due?: string
  assignee?: string
}

export interface KanbanColumn {
  id: string
  title: string
  tasks: KanbanTask[]
}

export const TEAM = Array.from({ length: 5 }, (_, i) => demoPerson(7000 + i).name)

const TASKS = [
  'Set up CI pipeline', 'Design onboarding flow', 'Fix Android safe-area padding', 'Write release notes', 'Add dark mode charts',
  'Audit accessibility', 'Implement CSV export', 'Review Tauri capabilities', 'Optimise bundle size', 'Translate settings page',
  'Add keyboard shortcuts', 'Profile table rendering', 'Sign Windows installer', 'Update app icons',
]

export function demoBoard(today = new Date()): KanbanColumn[] {
  const rng = createRng(31337)
  const titles = rng.shuffle(TASKS)
  const columns: KanbanColumn[] = [
    { id: 'backlog', title: 'Backlog', tasks: [] },
    { id: 'todo', title: 'To do', tasks: [] },
    { id: 'doing', title: 'In progress', tasks: [] },
    { id: 'done', title: 'Done', tasks: [] },
  ]
  titles.forEach((title, i) => {
    const due = new Date(today)
    due.setDate(today.getDate() + rng.int(-3, 21))
    columns[i % columns.length]!.tasks.push({
      id: `t${i + 1}`,
      title,
      priority: rng.pick(PRIORITIES),
      due: rng.bool(0.8) ? due.toISOString().slice(0, 10) : undefined,
      assignee: rng.bool(0.85) ? rng.pick(TEAM) : undefined,
    })
  })
  return columns
}

/** Move a task to `toColumn` at `toIndex` (end when omitted). Returns a new board. */
export function moveTask(board: KanbanColumn[], taskId: string, toColumn: string, toIndex?: number): KanbanColumn[] {
  const task = board.flatMap((c) => c.tasks).find((t) => t.id === taskId)
  if (!task || !board.some((c) => c.id === toColumn)) return board
  const stripped = board.map((c) => ({ ...c, tasks: c.tasks.filter((t) => t.id !== taskId) }))
  return stripped.map((c) => {
    if (c.id !== toColumn) return c
    const tasks = [...c.tasks]
    tasks.splice(toIndex ?? tasks.length, 0, task)
    return { ...c, tasks }
  })
}

export function upsertTask(board: KanbanColumn[], columnId: string, task: KanbanTask): KanbanColumn[] {
  const exists = board.some((c) => c.tasks.some((t) => t.id === task.id))
  return board.map((c) => {
    if (exists) return { ...c, tasks: c.tasks.map((t) => (t.id === task.id ? task : t)) }
    return c.id === columnId ? { ...c, tasks: [...c.tasks, task] } : c
  })
}

export function removeTask(board: KanbanColumn[], taskId: string): KanbanColumn[] {
  return board.map((c) => ({ ...c, tasks: c.tasks.filter((t) => t.id !== taskId) }))
}

export function isBoard(raw: unknown): raw is KanbanColumn[] {
  return (
    Array.isArray(raw) &&
    raw.every((c) => c && typeof c.id === 'string' && Array.isArray(c.tasks) && c.tasks.every((t: KanbanTask) => typeof t.id === 'string' && PRIORITIES.includes(t.priority)))
  )
}
