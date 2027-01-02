<script setup lang="ts">
import { InfoIcon, LockIcon, LockOpenIcon, ShieldAlertIcon } from '@lucide/vue'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import PasswordInput from '@/components/shared/PasswordInput.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { useConfirm } from '@/composables/useConfirm'
import { IS_MOBILE_BUILD, isTauri } from '@/composables/usePlatform'
import { accessErrorText, newPasswordProblem, normalizePassword, NO_PASSWORD_WARNING, type AutoLock } from '@/services/access'
import { reportError } from '@/services/errors'
import { useAccessStore } from '@/stores/access'

const access = useAccessStore()
const preview = computed(() => access.status === 'inactive')
/** On a computer a window stays visible while another one is used, so only hiding it locks. */
const onComputer = isTauri() && !IS_MOBILE_BUILD
const confirm = useConfirm()

// ------------------------------------------------------------ auto-lock
interface Choice {
  value: number
  label: string
}
const IDLE_CHOICES: Choice[] = [
  { value: 0, label: 'Never' },
  { value: 1, label: 'After 1 minute' },
  { value: 5, label: 'After 5 minutes' },
  { value: 15, label: 'After 15 minutes' },
  { value: 30, label: 'After 30 minutes' },
]
const GRACE_CHOICES: Choice[] = [
  { value: 0, label: 'Immediately' },
  { value: 30, label: 'After 30 seconds' },
  { value: 60, label: 'After 1 minute' },
  { value: 300, label: 'After 5 minutes' },
]

/** Keep a stored value that is not in the list selectable. */
function withCurrent(choices: Choice[], value: number, label: (v: number) => string): Choice[] {
  return choices.some((c) => c.value === value) ? choices : [...choices, { value, label: label(value) }].sort((a, b) => a.value - b.value)
}
const idleChoices = computed(() => withCurrent(IDLE_CHOICES, access.autoLock.idleMinutes, (v) => `After ${v} minutes`))
const graceChoices = computed(() => withCurrent(GRACE_CHOICES, access.autoLock.backgroundGraceSeconds, (v) => `After ${v} seconds`))

const savingAutoLock = ref(false)
async function saveAutoLock(change: Partial<AutoLock>) {
  savingAutoLock.value = true
  try {
    await access.setAutoLock({ ...access.autoLock, ...change })
  } catch (e) {
    reportError(e, 'Saving the auto-lock setting failed')
  } finally {
    savingAutoLock.value = false
  }
}

async function lockNow() {
  try {
    await access.lock()
  } catch (e) {
    reportError(e, 'Locking failed')
  }
}

// ------------------------------------------------------ change password
const current = ref('')
const next = ref('')
const repeat = ref('')
const tried = ref(false)
const changing = ref(false)
const changeError = ref<string | null>(null)

const nextProblem = computed(() => newPasswordProblem(next.value))
const mismatch = computed(() => normalizePassword(next.value) !== normalizePassword(repeat.value))
const showNextProblem = computed(() => (tried.value || next.value.length > 0) && nextProblem.value !== null)
const showMismatch = computed(() => (tried.value || repeat.value.length > 0) && !nextProblem.value && mismatch.value)

/** Change the password, or set a first one when there is none (no current password then). */
async function changePassword() {
  tried.value = true
  changeError.value = null
  const had = access.hasPassword
  if ((had && !current.value) || nextProblem.value || mismatch.value || preview.value) return
  changing.value = true
  try {
    await access.changePassword(had ? current.value : '', next.value)
    current.value = next.value = repeat.value = ''
    tried.value = false
    toast.success(had ? 'Admin password changed' : 'Admin password set. Cuneva now locks.')
  } catch (e) {
    changeError.value = accessErrorText(e)
    current.value = ''
  } finally {
    changing.value = false
  }
}

// ------------------------------------------------------ remove password
const removeCurrent = ref('')
const removing = ref(false)
const removeError = ref<string | null>(null)

async function removePassword() {
  removeError.value = null
  if (!removeCurrent.value || preview.value) return
  const ok = await confirm({
    title: 'Remove the admin password?',
    description: NO_PASSWORD_WARNING,
    confirmLabel: 'Remove password',
    destructive: true,
  })
  if (!ok) return
  removing.value = true
  try {
    await access.removePassword(removeCurrent.value)
    toast.success('Admin password removed. Cuneva no longer locks.')
  } catch (e) {
    removeError.value = accessErrorText(e)
  } finally {
    removeCurrent.value = ''
    removing.value = false
  }
}
</script>

<template>
  <div class="space-y-6">
    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertTitle>Browser preview</AlertTitle>
      <AlertDescription>The app lock works only in the Cuneva app. These settings are shown here but cannot be changed.</AlertDescription>
    </Alert>
    <Alert v-if="!access.hasPassword" variant="destructive">
      <ShieldAlertIcon aria-hidden="true" />
      <AlertTitle>No admin password</AlertTitle>
      <AlertDescription>Cuneva never locks, so anyone who can use this device can open it. Set a password below to turn on the app lock.</AlertDescription>
    </Alert>

    <Card v-if="access.hasPassword">
      <CardHeader>
        <CardTitle class="text-base">App lock</CardTitle>
        <CardDescription>The admin password locks the app on this device. It does not encrypt your data.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div>
            <Label for="idle-lock">Lock when idle</Label>
            <p class="text-muted-foreground text-sm">Lock after this long without a tap or key press.</p>
          </div>
          <NativeSelect
            id="idle-lock"
            class="w-48"
            :model-value="access.autoLock.idleMinutes"
            :disabled="preview || savingAutoLock"
            @update:model-value="(v) => saveAutoLock({ idleMinutes: Number(v) })"
          >
            <NativeSelectOption v-for="c in idleChoices" :key="c.value" :value="c.value">{{ c.label }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div>
            <Label for="background-lock">Lock in the background</Label>
            <p v-if="onComputer" class="text-muted-foreground text-sm">
              Locks only when the whole window is hidden. Switching to another window does not lock Cuneva: use Lock when idle, or Lock now.
            </p>
            <p v-else class="text-muted-foreground text-sm">Lock when you switch to another app. Choosing a file does not lock it.</p>
          </div>
          <Switch
            id="background-lock"
            :model-value="access.autoLock.lockOnBackground"
            :disabled="preview || savingAutoLock"
            @update:model-value="(v: boolean) => saveAutoLock({ lockOnBackground: v })"
          />
        </div>
        <div v-if="access.autoLock.lockOnBackground" class="flex flex-wrap items-center justify-between gap-4">
          <Label for="background-grace">Wait before locking</Label>
          <NativeSelect
            id="background-grace"
            class="w-48"
            :model-value="access.autoLock.backgroundGraceSeconds"
            :disabled="preview || savingAutoLock"
            @update:model-value="(v) => saveAutoLock({ backgroundGraceSeconds: Number(v) })"
          >
            <NativeSelectOption v-for="c in graceChoices" :key="c.value" :value="c.value">{{ c.label }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <Button variant="outline" :disabled="preview" @click="lockNow"><LockIcon aria-hidden="true" /> Lock now</Button>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">{{ access.hasPassword ? 'Change the admin password' : 'Set an admin password' }}</CardTitle>
        <CardDescription v-if="access.hasPassword">You need the current password. The new one applies on this device only.</CardDescription>
        <CardDescription v-else>
          It locks the app on this device. It does not encrypt your data, and it is never stored in a backup.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form class="space-y-4" novalidate @submit.prevent="changePassword">
          <div v-if="access.hasPassword" class="space-y-2">
            <Label for="current-password">Current password</Label>
            <PasswordInput
              id="current-password"
              v-model="current"
              autocomplete="current-password"
              :disabled="preview"
              :aria-invalid="(tried && !current) || undefined"
            />
          </div>
          <div class="space-y-2">
            <Label for="next-password">New password</Label>
            <PasswordInput
              id="next-password"
              v-model="next"
              autocomplete="new-password"
              :disabled="preview"
              :aria-invalid="showNextProblem || undefined"
              aria-describedby="next-password-hint"
            />
            <p id="next-password-hint" class="text-sm" :class="showNextProblem ? 'text-destructive' : 'text-muted-foreground'">
              {{ showNextProblem ? nextProblem : 'At least 8 characters.' }}
            </p>
          </div>
          <div class="space-y-2">
            <Label for="repeat-password">Repeat the new password</Label>
            <PasswordInput
              id="repeat-password"
              v-model="repeat"
              autocomplete="new-password"
              :disabled="preview"
              :aria-invalid="showMismatch || undefined"
              :aria-describedby="showMismatch ? 'repeat-password-error' : undefined"
            />
            <p v-if="showMismatch" id="repeat-password-error" class="text-destructive text-sm">The new passwords do not match.</p>
          </div>
          <p v-if="changeError" class="text-destructive text-sm" role="alert">{{ changeError }}</p>
          <Button type="submit" :disabled="changing || preview">
            <Spinner v-if="changing" class="size-4" />
            {{ access.hasPassword ? 'Change password' : 'Set password' }}
          </Button>
        </form>
      </CardContent>
    </Card>

    <Card v-if="access.hasPassword">
      <CardHeader>
        <CardTitle class="text-base">Remove the admin password</CardTitle>
        <CardDescription>Cuneva then opens without a password and never locks. You can set a new one at any time.</CardDescription>
      </CardHeader>
      <CardContent>
        <form class="space-y-4" novalidate @submit.prevent="removePassword">
          <div class="space-y-2">
            <Label for="remove-current-password">Current password</Label>
            <PasswordInput
              id="remove-current-password"
              v-model="removeCurrent"
              autocomplete="current-password"
              :disabled="preview || removing"
              :aria-invalid="removeError ? true : undefined"
              :aria-describedby="removeError ? 'remove-password-error' : undefined"
            />
          </div>
          <p v-if="removeError" id="remove-password-error" class="text-destructive text-sm" role="alert">{{ removeError }}</p>
          <Button type="submit" variant="outline" :disabled="!removeCurrent || removing || preview">
            <Spinner v-if="removing" class="size-4" />
            <LockOpenIcon v-else aria-hidden="true" />
            Remove password
          </Button>
        </form>
      </CardContent>
    </Card>
  </div>
</template>
