<script setup lang="ts">
import {
  ArchiveRestoreIcon,
  CircleAlertIcon,
  DatabaseBackupIcon,
  DownloadIcon,
  FolderOpenIcon,
  HardDriveIcon,
  InfoIcon,
  KeyRoundIcon,
  LockIcon,
  ShieldAlertIcon,
  ShieldCheckIcon,
  TriangleAlertIcon,
} from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import PageHeader from '@/components/shared/PageHeader.vue'
import PasswordInput from '@/components/shared/PasswordInput.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { accessErrorKind, accessErrorText, newPasswordProblem, normalizePassword } from '@/services/access'
import {
  BACKUP_REMINDER_TOAST,
  backupApi,
  backupFileName,
  chooseBackupSource,
  chooseBackupTarget,
  describeContents,
  formatBytes,
  formatWhen,
  KIND_LABEL,
  reloadAfterRestore,
  runRestore,
  type BackupStatus,
  type BackupSummary,
  type LocalBackup,
} from '@/services/backup'
import { errorMessage } from '@/services/db'
import { reportError } from '@/services/errors'
import { useAccessStore } from '@/stores/access'

const access = useAccessStore()
const preview = computed(() => access.status === 'inactive')

const status = ref<BackupStatus | null>(null)
const backups = ref<LocalBackup[]>([])
const loading = ref(true)
const loadError = ref<string | null>(null)

async function load() {
  if (preview.value) {
    loading.value = false
    return
  }
  loading.value = true
  loadError.value = null
  try {
    const [s, list] = await Promise.all([backupApi.status(), backupApi.list()])
    status.value = s
    backups.value = list
  } catch (e) {
    loadError.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}
onMounted(() => {
  // The page shows the reminder as a banner; a reminder toast from another page would cover it.
  toast.dismiss(BACKUP_REMINDER_TOAST)
  void load()
})

const ready = computed(() => !preview.value && !loading.value && !loadError.value && status.value !== null)

// ------------------------------------------------- what happens after the encryption choice
/** An action waiting for the user to choose encrypted or unencrypted backups. */
type Next = 'export' | 'auto' | null
let next: Next = null

async function continueWith(action: Next) {
  if (action === 'export') await exportBackup()
  else if (action === 'auto') await setAuto(true)
}

/** Run `action`, asking first whether backups are encrypted if that was never chosen. */
function withChoice(action: Exclude<Next, null>) {
  if (status.value?.choiceMade) return continueWith(action)
  next = action
  openChoice('first')
}

// ---------------------------------------------------------- unencrypted choice (first / off)
const choiceMode = ref<'first' | 'off' | null>(null)
const understood = ref(false)
const savingChoice = ref(false)

function openChoice(mode: 'first' | 'off') {
  understood.value = false
  choiceMode.value = mode
}

function closeChoice() {
  if (savingChoice.value) return
  choiceMode.value = null
  next = null
}

function chooseEncrypted() {
  choiceMode.value = null
  openPassword('set')
}

async function chooseUnencrypted() {
  if (!understood.value) return
  savingChoice.value = true
  try {
    status.value = await backupApi.setEncryption(false)
    choiceMode.value = null
    const action = next
    next = null
    await continueWith(action)
  } catch (e) {
    reportError(e, 'The setting could not be saved')
  } finally {
    savingChoice.value = false
  }
}

// --------------------------------------------------------------- backup password (set/change)
const passwordMode = ref<'set' | 'change' | null>(null)
const newBackupPassword = ref('')
const repeatBackupPassword = ref('')
const passwordTried = ref(false)
const savingPassword = ref(false)
const passwordError = ref<string | null>(null)

const passwordProblem = computed(() => newPasswordProblem(newBackupPassword.value))
const showPasswordProblem = computed(() => passwordTried.value && passwordProblem.value !== null)
const showPasswordMismatch = computed(
  () =>
    passwordTried.value &&
    normalizePassword(newBackupPassword.value) !== normalizePassword(repeatBackupPassword.value),
)

function openPassword(mode: 'set' | 'change') {
  newBackupPassword.value = ''
  repeatBackupPassword.value = ''
  passwordTried.value = false
  passwordError.value = null
  passwordMode.value = mode
}

function closePassword() {
  if (savingPassword.value) return
  passwordMode.value = null
  newBackupPassword.value = ''
  repeatBackupPassword.value = ''
  next = null
}

async function savePassword() {
  passwordTried.value = true
  passwordError.value = null
  if (showPasswordProblem.value || showPasswordMismatch.value) return
  savingPassword.value = true
  const changing = passwordMode.value === 'change'
  try {
    status.value = await backupApi.setEncryption(true, newBackupPassword.value)
    passwordMode.value = null
    newBackupPassword.value = ''
    repeatBackupPassword.value = ''
    toast.success(changing ? 'Backup password changed' : 'Backups are now encrypted', {
      description: changing ? 'Older backups still need the password they were made with.' : undefined,
    })
    const action = next
    next = null
    await continueWith(action)
  } catch (e) {
    passwordError.value = accessErrorText(e)
  } finally {
    savingPassword.value = false
  }
}

// ------------------------------------------------------------------------ settings switches
const savingSwitch = ref(false)

async function onEncryptChange(on: boolean) {
  if (!on) return openChoice('off')
  if (!status.value?.hasBackupPassword) return openPassword('set')
  savingSwitch.value = true
  try {
    status.value = await backupApi.setEncryption(true)
    toast.success('Backups are now encrypted')
  } catch (e) {
    reportError(e, 'The setting could not be saved')
  } finally {
    savingSwitch.value = false
  }
}

async function setAuto(on: boolean) {
  savingSwitch.value = true
  try {
    status.value = await backupApi.setAuto(on)
    if (on) {
      const made = await backupApi.auto()
      if (made) backups.value = await backupApi.list()
    }
  } catch (e) {
    reportError(e, 'The setting could not be saved')
  } finally {
    savingSwitch.value = false
  }
}

function onAutoChange(on: boolean) {
  if (on) void withChoice('auto')
  else void setAuto(false)
}

// ------------------------------------------------------------------------------------ export
const exporting = ref(false)

async function exportBackup() {
  exporting.value = true
  try {
    const target = await chooseBackupTarget()
    if (!target) return
    const summary = await backupApi.exportTo(target)
    toast.success(summary.encrypted ? 'Encrypted backup saved' : 'Backup saved', {
      description: `${describeContents(summary)}, ${formatBytes(summary.sizeBytes)}.`,
    })
    await load()
  } catch (e) {
    reportError(e, 'Saving the backup failed')
  } finally {
    exporting.value = false
  }
}

const savingCopy = ref<string | null>(null)
async function saveCopy(backup: LocalBackup) {
  savingCopy.value = backup.id
  try {
    const target = await chooseBackupTarget(backupFileName(new Date(backup.createdMs)))
    if (!target) return
    await backupApi.exportLocal(backup.id, target)
    toast.success('Copy saved')
    await load()
  } catch (e) {
    reportError(e, 'Saving the copy failed')
  } finally {
    savingCopy.value = null
  }
}

// ----------------------------------------------------------------------------------- restore
/**
 * A restore being confirmed. A picked encrypted file has no summary until its backup password
 * opens it; a kept encrypted backup is opened by the restore itself.
 */
type Pending =
  | { from: 'file'; source: string; summary: BackupSummary | null; backupPassword: string | null }
  | { from: 'device'; backup: LocalBackup }

const pending = ref<Pending | null>(null)
/** Ticked by the user: a restore replaces everything. Asked again for each restore. */
const replaceUnderstood = ref(false)
const choosing = ref(false)
const password = ref('')
const backupPassword = ref('')
const opening = ref(false)
const restoring = ref(false)
const restoreError = ref<string | null>(null)
const backupPasswordError = ref<string | null>(null)

async function chooseFile() {
  toast.dismiss()
  choosing.value = true
  try {
    const source = await chooseBackupSource()
    if (!source) return
    try {
      const summary = await backupApi.inspect(source)
      openConfirm({ from: 'file', source, summary, backupPassword: null })
    } catch (e) {
      if (accessErrorKind(e) !== 'backup-password-needed') throw e
      openConfirm({ from: 'file', source, summary: null, backupPassword: null })
    }
  } catch (e) {
    toast.error('This file cannot be restored', { description: accessErrorText(e) })
  } finally {
    choosing.value = false
  }
}

function openConfirm(p: Pending) {
  toast.dismiss()
  replaceUnderstood.value = false
  password.value = ''
  backupPassword.value = ''
  restoreError.value = null
  backupPasswordError.value = null
  pending.value = p
}

function closeConfirm() {
  if (restoring.value || opening.value) return
  pending.value = null
  password.value = ''
  backupPassword.value = ''
}

/** The picked file is encrypted and not opened yet. */
const needsOpening = computed(() => pending.value?.from === 'file' && pending.value.summary === null)
/** A kept backup is encrypted: its password goes with the restore. */
const needsBackupPasswordToRestore = computed(() => pending.value?.from === 'device' && pending.value.backup.encrypted)

const pendingWhen = computed(() => {
  const p = pending.value
  if (!p) return ''
  if (p.from === 'device') return formatWhen(p.backup.createdMs)
  return p.summary ? formatWhen(p.summary.createdAt) : ''
})

async function openEncrypted() {
  const p = pending.value
  if (!p || p.from !== 'file' || !backupPassword.value) return
  opening.value = true
  backupPasswordError.value = null
  try {
    const summary = await backupApi.inspect(p.source, backupPassword.value)
    pending.value = { ...p, summary, backupPassword: backupPassword.value }
    backupPassword.value = ''
  } catch (e) {
    backupPasswordError.value = accessErrorText(e)
    backupPassword.value = ''
  } finally {
    opening.value = false
  }
}

async function restore() {
  const p = pending.value
  if (!replaceUnderstood.value) return
  if (!p || (access.hasPassword && !password.value)) return
  if (needsBackupPasswordToRestore.value && !backupPassword.value) return
  restoring.value = true
  restoreError.value = null
  backupPasswordError.value = null
  try {
    const summary = await runRestore(() =>
      p.from === 'file'
        ? backupApi.restore(p.source, password.value, p.backupPassword)
        : backupApi.restoreLocal(p.backup.id, password.value, p.backup.encrypted ? backupPassword.value : null),
    )
    password.value = ''
    backupPassword.value = ''
    reloadAfterRestore(`Backup restored: ${describeContents(summary)}.`)
  } catch (e) {
    const kind = accessErrorKind(e)
    if (kind === 'wrong-backup-password') {
      backupPasswordError.value = accessErrorText(e)
      backupPassword.value = ''
    } else {
      restoreError.value = accessErrorText(e)
      password.value = ''
    }
    if (kind === 'locked') {
      pending.value = null
      access.markLocked()
    }
  } finally {
    restoring.value = false
  }
}
</script>

<template>
  <div class="mx-auto w-full max-w-4xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Backup" description="One portable file that restores on any phone, tablet or computer with Cuneva." :icon="DatabaseBackupIcon" />

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertTitle>Browser preview</AlertTitle>
      <AlertDescription>Backup and restore work only in the Cuneva app.</AlertDescription>
    </Alert>

    <div v-else-if="loading" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
      <Spinner class="size-4" /> Loading backups…
    </div>

    <Alert v-else-if="loadError" variant="destructive">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>Backups could not be loaded</AlertTitle>
      <AlertDescription>
        {{ loadError }}
        <Button variant="outline" size="sm" class="mt-2" @click="load">Try again</Button>
      </AlertDescription>
    </Alert>

    <Alert v-if="status?.reminderDue">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>{{ status.lastExportMs ? 'Time for a new backup' : 'You have not exported a backup yet' }}</AlertTitle>
      <AlertDescription>
        Your records are only on this device, and anything kept inside the app can be deleted when it is uninstalled. Export a
        backup to another place, such as a computer or a cloud folder you trust.
      </AlertDescription>
    </Alert>

    <!-- Settings -->
    <Card v-if="ready && status">
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <ShieldCheckIcon class="size-4" aria-hidden="true" />
          Backup settings
        </CardTitle>
        <CardDescription>These apply to every backup made from now on.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="min-w-0 flex-1">
            <Label for="encrypt-backups">Encrypt backups</Label>
            <p id="encrypt-backups-hint" class="text-muted-foreground text-sm">
              <template v-if="status.encrypted">Restoring a backup needs the backup password.</template>
              <template v-else-if="status.choiceMade">Backups are not encrypted: anyone with the file can read it.</template>
              <template v-else>Choose before your first backup.</template>
            </p>
          </div>
          <Switch
            id="encrypt-backups"
            aria-describedby="encrypt-backups-hint"
            :model-value="status.encrypted"
            :disabled="savingSwitch"
            @update:model-value="(v: boolean) => onEncryptChange(v)"
          />
        </div>
        <Button v-if="status.hasBackupPassword" variant="outline" size="sm" @click="openPassword('change')">
          <KeyRoundIcon aria-hidden="true" />
          Change backup password
        </Button>
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="min-w-0 flex-1">
            <Label for="auto-backups">Automatic daily backups</Label>
            <p id="auto-backups-hint" class="text-muted-foreground text-sm">
              One each day you unlock the app, kept on this device (the newest {{ status.autoKeep }}).
            </p>
          </div>
          <Switch
            id="auto-backups"
            aria-describedby="auto-backups-hint"
            :model-value="status.autoEnabled"
            :disabled="savingSwitch"
            @update:model-value="(v: boolean) => onAutoChange(v)"
          />
        </div>
      </CardContent>
    </Card>

    <!-- Export -->
    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <DownloadIcon class="size-4" aria-hidden="true" />
          Export a backup
          <Badge v-if="status?.encrypted" variant="secondary"><LockIcon aria-hidden="true" /> Encrypted</Badge>
          <Badge v-else-if="status?.choiceMade" variant="outline">Not encrypted</Badge>
        </CardTitle>
        <CardDescription>
          Saves all your records in one <span class="font-mono">.cunevabak</span> file, in a place you choose.
          <template v-if="status?.lastExportMs"> Last export: {{ formatWhen(status.lastExportMs) }}.</template>
        </CardDescription>
      </CardHeader>
      <CardContent>
        <Button :disabled="!ready || exporting" @click="withChoice('export')">
          <Spinner v-if="exporting" class="size-4" />
          <DownloadIcon v-else aria-hidden="true" />
          Export backup
        </Button>
      </CardContent>
    </Card>

    <!-- Restore -->
    <Card>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <ArchiveRestoreIcon class="size-4" aria-hidden="true" />
          Restore from a file
        </CardTitle>
        <CardDescription>
          Replaces all records on this device with the backup. A safety backup of the current records is kept first. Your
          admin password stays the same.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <Button variant="outline" :disabled="preview || loading || choosing" @click="chooseFile">
          <Spinner v-if="choosing" class="size-4" />
          <FolderOpenIcon v-else aria-hidden="true" />
          Choose a backup file
        </Button>
      </CardContent>
    </Card>

    <!-- On this device -->
    <Card v-if="ready">
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <HardDriveIcon class="size-4" aria-hidden="true" />
          Backups on this device
        </CardTitle>
        <CardDescription>
          Automatic backups (when switched on) and the newest {{ status?.safetyKeep }} made before a restore. They can be
          deleted when the app is uninstalled.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <p v-if="backups.length === 0" class="text-muted-foreground text-sm">
          No backups on this device.
          <template v-if="status?.autoEnabled"> The first one is made the next time you unlock the app.</template>
        </p>
        <ul v-else class="divide-y" aria-label="Backups on this device">
          <li v-for="b in backups" :key="b.id" class="flex flex-wrap items-center justify-between gap-3 py-3">
            <div class="min-w-0 space-y-1">
              <div class="flex flex-wrap items-center gap-2">
                <span class="text-sm font-medium">{{ formatWhen(b.createdMs) }}</span>
                <Badge :variant="b.kind === 'safety' ? 'outline' : 'secondary'">{{ KIND_LABEL[b.kind] }}</Badge>
                <Badge v-if="b.encrypted" variant="outline"><LockIcon aria-hidden="true" /> Encrypted</Badge>
              </div>
              <p class="text-muted-foreground text-xs">
                {{ formatBytes(b.sizeBytes) }}<template v-if="b.appVersion"> · app {{ b.appVersion }}</template>
              </p>
            </div>
            <div class="flex gap-2">
              <Button
                variant="outline"
                size="sm"
                :disabled="savingCopy === b.id"
                :aria-label="`Save a copy of the backup from ${formatWhen(b.createdMs)}`"
                @click="saveCopy(b)"
              >
                <Spinner v-if="savingCopy === b.id" class="size-4" />
                Save a copy
              </Button>
              <Button
                variant="outline"
                size="sm"
                :aria-label="`Restore the backup from ${formatWhen(b.createdMs)}`"
                @click="openConfirm({ from: 'device', backup: b })"
              >
                Restore
              </Button>
            </div>
          </li>
        </ul>
      </CardContent>
    </Card>

    <!-- Unencrypted: first choice, or turning encryption off -->
    <Dialog :open="choiceMode !== null" @update:open="(o) => !o && closeChoice()">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ choiceMode === 'off' ? 'Stop encrypting backups?' : 'Encrypt your backups?' }}</DialogTitle>
          <DialogDescription>
            <template v-if="choiceMode === 'off'">
              Backups made from now on will not be encrypted. Backups already made keep their password.
            </template>
            <template v-else>
              With a backup password, nobody can read a backup file without it. You set it once; every backup uses it.
            </template>
          </DialogDescription>
        </DialogHeader>
        <Button v-if="choiceMode === 'first'" @click="chooseEncrypted">
          <KeyRoundIcon aria-hidden="true" />
          Set a backup password
        </Button>
        <Alert>
          <ShieldAlertIcon aria-hidden="true" />
          <AlertTitle>Without encryption</AlertTitle>
          <AlertDescription>
            Anyone who has the file can read your records. The admin password is not in it and does not protect it.
          </AlertDescription>
        </Alert>
        <div class="flex items-start gap-3">
          <Checkbox id="understood" v-model="understood" class="mt-0.5" />
          <Label for="understood" class="leading-snug font-normal">
            I understand that anyone with an unencrypted backup file can read my records.
          </Label>
        </div>
        <DialogFooter>
          <Button variant="ghost" :disabled="savingChoice" @click="closeChoice">Cancel</Button>
          <Button variant="outline" :disabled="!understood || savingChoice" @click="chooseUnencrypted">
            <Spinner v-if="savingChoice" class="size-4" />
            {{ choiceMode === 'off' ? 'Stop encrypting' : 'Continue without encryption' }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <!-- Set or change the backup password -->
    <Dialog :open="passwordMode !== null" @update:open="(o) => !o && closePassword()">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ passwordMode === 'change' ? 'Change the backup password' : 'Set a backup password' }}</DialogTitle>
          <DialogDescription>
            Backups made from now on need this password to restore.
            <template v-if="passwordMode === 'change'"> Older backups still need the password they were made with.</template>
          </DialogDescription>
        </DialogHeader>
        <Alert variant="destructive">
          <ShieldAlertIcon aria-hidden="true" />
          <AlertTitle>Write it down somewhere safe</AlertTitle>
          <AlertDescription>
            If you forget it, backups made with it cannot be opened by anyone, including you. It is not stored on this device.
          </AlertDescription>
        </Alert>
        <form id="backup-password-form" class="space-y-4" novalidate @submit.prevent="savePassword">
          <div class="space-y-2">
            <Label for="backup-password">Backup password</Label>
            <PasswordInput
              id="backup-password"
              v-model="newBackupPassword"
              autocomplete="new-password"
              :disabled="savingPassword"
              :aria-invalid="showPasswordProblem || undefined"
              aria-describedby="backup-password-hint"
            />
            <p id="backup-password-hint" class="text-sm" :class="showPasswordProblem ? 'text-destructive' : 'text-muted-foreground'">
              {{ showPasswordProblem ? passwordProblem : 'At least 8 characters. It can differ from the admin password.' }}
            </p>
          </div>
          <div class="space-y-2">
            <Label for="backup-password-repeat">Repeat the backup password</Label>
            <PasswordInput
              id="backup-password-repeat"
              v-model="repeatBackupPassword"
              autocomplete="new-password"
              :disabled="savingPassword"
              :aria-invalid="showPasswordMismatch || undefined"
              :aria-describedby="showPasswordMismatch ? 'backup-password-mismatch' : undefined"
            />
            <p v-if="showPasswordMismatch" id="backup-password-mismatch" class="text-destructive text-sm">
              The passwords do not match.
            </p>
          </div>
          <p v-if="passwordError" class="text-destructive text-sm" role="alert">{{ passwordError }}</p>
        </form>
        <DialogFooter>
          <Button variant="ghost" :disabled="savingPassword" @click="closePassword">Cancel</Button>
          <Button type="submit" form="backup-password-form" :disabled="savingPassword">
            <Spinner v-if="savingPassword" class="size-4" />
            {{ passwordMode === 'change' ? 'Change password' : 'Encrypt backups' }}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>

    <!-- Restore -->
    <Dialog :open="pending !== null" @update:open="(o) => !o && closeConfirm()">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ needsOpening ? 'Open this backup' : 'Restore this backup?' }}</DialogTitle>
          <DialogDescription>
            <template v-if="needsOpening">This backup is encrypted. Enter its backup password to see what it holds.</template>
            <template v-else>
              Check that this is the backup you want.
            </template>
          </DialogDescription>
        </DialogHeader>

        <form v-if="needsOpening" id="open-form" class="space-y-2" novalidate @submit.prevent="openEncrypted">
          <Label for="open-backup-password">Backup password</Label>
          <PasswordInput
            id="open-backup-password"
            v-model="backupPassword"
            :disabled="opening"
            :aria-invalid="backupPasswordError ? true : undefined"
            :aria-describedby="backupPasswordError ? 'open-error' : undefined"
          />
          <p v-if="backupPasswordError" id="open-error" class="text-destructive text-sm" role="alert">
            {{ backupPasswordError }}
          </p>
        </form>

        <template v-else-if="pending">
          <Alert variant="destructive">
            <TriangleAlertIcon aria-hidden="true" />
            <AlertTitle>This replaces everything</AlertTitle>
            <AlertDescription>
              All accounts, transactions, budgets, schedules, rules and settings saved in Cuneva on this device are replaced by this backup.
              Nothing is merged: anything added after the backup was made is no longer in the app. A safety backup of the current records is
              kept on this device first.
            </AlertDescription>
          </Alert>
          <dl class="bg-muted/50 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 rounded-md p-3 text-sm">
            <dt class="text-muted-foreground">Made</dt>
            <dd>{{ pendingWhen }}</dd>
            <template v-if="pending.from === 'file' && pending.summary">
              <dt class="text-muted-foreground">Contains</dt>
              <dd>{{ describeContents(pending.summary) }}</dd>
              <dt class="text-muted-foreground">Size</dt>
              <dd>{{ formatBytes(pending.summary.sizeBytes) }}</dd>
              <dt class="text-muted-foreground">App version</dt>
              <dd>{{ pending.summary.appVersion }}</dd>
              <dt class="text-muted-foreground">Encrypted</dt>
              <dd>{{ pending.summary.encrypted ? 'Yes' : 'No' }}</dd>
            </template>
            <template v-else-if="pending.from === 'device'">
              <dt class="text-muted-foreground">Kind</dt>
              <dd>{{ KIND_LABEL[pending.backup.kind] }}</dd>
              <dt class="text-muted-foreground">Size</dt>
              <dd>{{ formatBytes(pending.backup.sizeBytes) }}</dd>
              <dt class="text-muted-foreground">Encrypted</dt>
              <dd>{{ pending.backup.encrypted ? 'Yes' : 'No' }}</dd>
            </template>
          </dl>
          <form id="restore-form" class="space-y-4" novalidate @submit.prevent="restore">
            <div v-if="needsBackupPasswordToRestore" class="space-y-2">
              <Label for="restore-backup-password">Backup password</Label>
              <PasswordInput
                id="restore-backup-password"
                v-model="backupPassword"
                :disabled="restoring"
                :aria-invalid="backupPasswordError ? true : undefined"
                :aria-describedby="backupPasswordError ? 'restore-backup-error' : undefined"
              />
              <p v-if="backupPasswordError" id="restore-backup-error" class="text-destructive text-sm" role="alert">
                {{ backupPasswordError }}
              </p>
            </div>
            <div v-if="access.hasPassword" class="space-y-2">
              <Label for="restore-password">Admin password</Label>
              <PasswordInput
                id="restore-password"
                v-model="password"
                :disabled="restoring"
                :aria-invalid="restoreError ? true : undefined"
                :aria-describedby="restoreError ? 'restore-error' : undefined"
              />
              <p v-if="restoreError" id="restore-error" class="text-destructive text-sm" role="alert">{{ restoreError }}</p>
            </div>
            <div class="flex items-start gap-3">
              <Checkbox id="replace-understood" v-model="replaceUnderstood" class="mt-0.5" :disabled="restoring" />
              <Label for="replace-understood" class="leading-snug font-normal">
                I understand that everything in Cuneva on this device is replaced.
              </Label>
            </div>
            <p v-if="restoreError && !access.hasPassword" class="text-destructive text-sm" role="alert">{{ restoreError }}</p>
          </form>
        </template>

        <DialogFooter>
          <Button variant="ghost" :disabled="restoring || opening" @click="closeConfirm">Cancel</Button>
          <Button v-if="needsOpening" type="submit" form="open-form" :disabled="!backupPassword || opening">
            <Spinner v-if="opening" class="size-4" />
            Open backup
          </Button>
          <Button
            v-else
            type="submit"
            form="restore-form"
            variant="destructive"
            :disabled="!replaceUnderstood || (access.hasPassword && !password) || (needsBackupPasswordToRestore && !backupPassword) || restoring"
          >
            <Spinner v-if="restoring" class="size-4" />
            Replace everything
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  </div>
</template>
