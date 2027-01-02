import { onMounted, watch } from 'vue'
import { useRouter } from 'vue-router'
import { toast } from 'vue-sonner'
import { BACKUP_REMINDER_TOAST, backupApi, takeRestoredMessage } from '@/services/backup'
import { reportError } from '@/services/errors'
import { log } from '@/services/native'
import { useAccessStore } from '@/stores/access'

/** Shown at most once per app start. */
let reminded = false

/**
 * Backup chores that follow the lock, installed once in App.vue (PROJECT_SHEET D8):
 * - after each unlock, make the daily automatic backup if they are switched on and one is due
 *   (Rust decides);
 * - once per app start, remind the user to export a copy when the last export is 30+ days old,
 *   because the records (and any automatic backups) are deleted with the app;
 * - after a restore reloaded the app, say that it worked, and skip the reminder this time so it
 *   does not cover that message.
 */
export function useBackupDuties() {
  const access = useAccessStore()
  const router = useRouter()

  onMounted(() => {
    const restored = takeRestoredMessage()
    if (restored) {
      reminded = true
      toast.success(restored)
    }
  })

  async function afterUnlock() {
    try {
      const made = await backupApi.auto()
      if (made) void log('info', `Automatic backup ${made.fileName}`)
      if (reminded) return
      const status = await backupApi.status()
      if (status.reminderDue) {
        reminded = true
        // The Backup page shows the same reminder as a banner.
        if (router.currentRoute.value.path === '/backup') return
        toast('Export a backup', {
          id: BACKUP_REMINDER_TOAST,
          description: 'Your records are only on this device and can be deleted when the app is uninstalled. Save a backup somewhere else.',
          action: { label: 'Back up', onClick: () => void router.push('/backup') },
          duration: 10_000,
        })
      }
    } catch (e) {
      reportError(e, 'The automatic backup failed')
    }
  }

  watch(
    () => access.status,
    (status, was) => {
      if (status === 'unlocked' && was !== 'unlocked') void afterUnlock()
    },
    { immediate: true },
  )
}
