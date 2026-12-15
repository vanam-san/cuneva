import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { registerDemoReset } from '@/lib/demoData'

export type NotificationKind = 'info' | 'success' | 'warning' | 'error'

export interface AppNotification {
  id: string
  kind: NotificationKind
  title: string
  body: string
  /** ISO-8601 timestamp. */
  createdAt: string
  read: boolean
}

/** Deterministic demo notifications; timestamps are relative to `now`. */
export function demoNotifications(now = new Date()): AppNotification[] {
  const ago = (minutes: number) => new Date(now.getTime() - minutes * 60_000).toISOString()
  return [
    { id: 'n1', kind: 'success', title: 'Build finished', body: 'Linux debug bundle compiled in 54s.', createdAt: ago(4), read: false },
    { id: 'n2', kind: 'info', title: 'New team member', body: 'Jordan Patel joined the Design workspace.', createdAt: ago(38), read: false },
    { id: 'n3', kind: 'warning', title: 'Storage almost full', body: 'Demo media library is at 86% of its quota.', createdAt: ago(130), read: false },
    { id: 'n4', kind: 'info', title: 'Weekly report ready', body: 'Revenue grew 12.4% week over week.', createdAt: ago(60 * 26), read: true },
    { id: 'n5', kind: 'error', title: 'Sync failed', body: 'Simulated integration could not reach the server.', createdAt: ago(60 * 50), read: true },
  ]
}

export const useNotificationsStore = defineStore('notifications', () => {
  const items = ref<AppNotification[]>(demoNotifications())

  const unreadCount = computed(() => items.value.filter((n) => !n.read).length)

  function markRead(id: string) {
    const item = items.value.find((n) => n.id === id)
    if (item) item.read = true
  }
  function markAllRead() {
    items.value.forEach((n) => (n.read = true))
  }
  function remove(id: string) {
    items.value = items.value.filter((n) => n.id !== id)
  }
  function clear() {
    items.value = []
  }
  function resetDemo() {
    items.value = demoNotifications()
  }
  registerDemoReset('notifications', resetDemo)

  return { items, unreadCount, markRead, markAllRead, remove, clear, resetDemo }
})
