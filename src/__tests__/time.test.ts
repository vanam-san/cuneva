import { describe, expect, it } from 'vitest'
import { demoNotifications } from '@/stores/notifications'
import { formatRelativeTime } from '@/utils/time'

const now = new Date('2026-06-01T12:00:00Z')

describe('formatRelativeTime', () => {
  it('formats minutes, hours and days', () => {
    expect(formatRelativeTime(new Date(now.getTime() - 5 * 60_000), now)).toBe('5 minutes ago')
    expect(formatRelativeTime(new Date(now.getTime() - 3 * 3600_000), now)).toBe('3 hours ago')
    expect(formatRelativeTime(new Date(now.getTime() - 24 * 3600_000), now)).toBe('yesterday')
  })

  it('treats sub-minute differences as now', () => {
    expect(formatRelativeTime(now, now)).toBe('now')
  })
})

describe('demoNotifications', () => {
  it('is deterministic for a given reference time', () => {
    expect(demoNotifications(now)).toEqual(demoNotifications(now))
    expect(demoNotifications(now).filter((n) => !n.read)).toHaveLength(3)
  })
})
