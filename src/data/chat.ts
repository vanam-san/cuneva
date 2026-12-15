import { createRng } from '@/lib/random'
import { demoPerson } from './dashboard'

export interface ChatAttachment {
  name: string
  size: number
}
export interface ChatMessage {
  id: string
  from: 'me' | 'them'
  text: string
  /** ISO timestamp */
  at: string
  attachments?: ChatAttachment[]
}
export interface Conversation {
  id: string
  name: string
  initials: string
  online: boolean
  unread: number
  messages: ChatMessage[]
}

const LINES = [
  'Did you see the new build?', 'Looks great on Android too.', 'Can you review my PR when you get a chance?', 'Sure, after lunch.',
  'The chart colours look off in dark mode.', 'Fixed it, pushing now.', 'Are we still on for the demo tomorrow?', 'Yes, 10am.',
  'I updated the docs.', 'Thanks!', 'Weekend plans?', 'Hiking if the weather holds.',
]
export const AUTO_REPLIES = ['Got it 👍', 'Sounds good!', 'Let me check and get back to you.', 'Nice, thanks for sharing.', 'Haha, agreed.']

export function demoConversations(now = new Date()): Conversation[] {
  const rng = createRng(2024)
  return Array.from({ length: 6 }, (_, c) => {
    const person = demoPerson(8000 + c)
    const count = c === 5 ? 0 : rng.int(3, 8)
    const start = now.getTime() - (c + 1) * 3_600_000 * rng.int(1, 20)
    return {
      id: `c${c + 1}`,
      name: person.name,
      initials: person.initials,
      online: rng.bool(0.5),
      unread: c < 2 ? rng.int(1, 3) : 0,
      messages: Array.from({ length: count }, (_, m) => ({
        id: `c${c + 1}m${m + 1}`,
        from: m % 2 === 0 ? 'them' : 'me',
        text: rng.pick(LINES),
        at: new Date(start + m * 4 * 60_000).toISOString(),
      })),
    }
  })
}

export function searchConversations(list: Conversation[], query: string): Conversation[] {
  const q = query.trim().toLowerCase()
  if (!q) return list
  return list.filter((c) => c.name.toLowerCase().includes(q) || c.messages.some((m) => m.text.toLowerCase().includes(q)))
}

export function isConversationList(raw: unknown): raw is Conversation[] {
  return Array.isArray(raw) && raw.every((c) => c && typeof c.id === 'string' && Array.isArray(c.messages))
}
