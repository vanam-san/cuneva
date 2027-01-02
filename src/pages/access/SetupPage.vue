<script setup lang="ts">
import {
  ArchiveRestoreIcon,
  ArrowLeftIcon,
  ArrowRightIcon,
  CircleAlertIcon,
  FilePlus2Icon,
  FolderOpenIcon,
  InfoIcon,
  KeyRoundIcon,
  LockIcon,
  ShieldAlertIcon,
} from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import PasswordInput from '@/components/shared/PasswordInput.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { accessApi, accessErrorKind, accessErrorText, newPasswordProblem, normalizePassword, NO_PASSWORD_WARNING } from '@/services/access'
import {
  backupApi,
  chooseBackupSource,
  describeContents,
  formatBytes,
  formatWhen,
  reloadAfterRestore,
  runRestore,
  type BackupSummary,
} from '@/services/backup'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type Currency } from '@/services/ledger'
import { useAccessStore } from '@/stores/access'

const access = useAccessStore()
const router = useRouter()
const confirm = useConfirm()
const preview = computed(() => access.status === 'inactive')

/** Start fresh (choose a currency) or restore a backup (choose a file); both end with a new password. */
const mode = ref<'create' | 'restore'>('create')
const STEPS = computed(() => (mode.value === 'restore' ? ['Start', 'Backup', 'Password'] : ['Start', 'Currency', 'Password']))
const step = ref(0)

function start(next: 'create' | 'restore') {
  mode.value = next
  step.value = 1
}

// Restore: the chosen file and what Rust found in it. An encrypted file shows its contents only
// after its backup password opens it; that password goes with the restore.
const source = ref<string | null>(null)
const summary = ref<BackupSummary | null>(null)
/** Ticked by the user when this device already holds records: the restore replaces them. */
const replaceUnderstood = ref(false)
const encrypted = ref(false)
const backupPassword = ref('')
const openedWith = ref<string | null>(null)
const choosing = ref(false)
const opening = ref(false)
const chooseError = ref<string | null>(null)
const openError = ref<string | null>(null)

async function chooseBackup() {
  choosing.value = true
  chooseError.value = null
  openError.value = null
  try {
    const picked = await chooseBackupSource()
    if (!picked) return
    replaceUnderstood.value = false
    source.value = null
    summary.value = null
    encrypted.value = false
    openedWith.value = null
    backupPassword.value = ''
    try {
      summary.value = await backupApi.inspect(picked)
    } catch (e) {
      if (accessErrorKind(e) !== 'backup-password-needed') throw e
      encrypted.value = true
    }
    source.value = picked
  } catch (e) {
    source.value = null
    summary.value = null
    chooseError.value = accessErrorText(e)
  } finally {
    choosing.value = false
  }
}

async function openBackup() {
  if (!source.value || !backupPassword.value) return
  opening.value = true
  openError.value = null
  try {
    summary.value = await backupApi.inspect(source.value, backupPassword.value)
    openedWith.value = backupPassword.value
  } catch (e) {
    openError.value = accessErrorText(e)
  } finally {
    backupPassword.value = ''
    opening.value = false
  }
}

const currencies = ref<Currency[]>([])
const existingData = ref(false)
const loading = ref(true)
const loadError = ref<string | null>(null)
const baseCurrency = ref('INR')

const password = ref('')
const confirmPassword = ref('')
const triedSubmit = ref(false)
const submitting = ref(false)
const submitError = ref<string | null>(null)

const passwordProblem = computed(() => newPasswordProblem(password.value))
const mismatch = computed(() => normalizePassword(password.value) !== normalizePassword(confirmPassword.value))
const showPasswordProblem = computed(() => (triedSubmit.value || password.value.length > 0) && passwordProblem.value !== null)
const showMismatch = computed(() => (triedSubmit.value || confirmPassword.value.length > 0) && !passwordProblem.value && mismatch.value)

/** Enabled currencies first, then the rest alphabetically by code. */
const sortedCurrencies = computed(() =>
  [...currencies.value].sort((a, b) => Number(b.enabled) - Number(a.enabled) || a.code.localeCompare(b.code)),
)

async function load() {
  loading.value = true
  loadError.value = null
  try {
    if (preview.value) {
      currencies.value = await ledgerBackend().currencyList()
    } else {
      const options = await accessApi.setupOptions()
      currencies.value = options.currencies
      existingData.value = options.existingData
    }
    baseCurrency.value = currencies.value.find((c) => c.isBase)?.code ?? 'INR'
  } catch (e) {
    loadError.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}
onMounted(load)

/** Finish setup with `chosen` as the admin password, or with none (`null`, D26). */
async function complete(chosen: string | null) {
  submitting.value = true
  try {
    if (mode.value === 'restore') {
      if (!source.value) return
      const restored = summary.value
      await runRestore(() => access.setupRestore(source.value as string, chosen, openedWith.value))
      openedWith.value = null
      password.value = confirmPassword.value = ''
      reloadAfterRestore(restored ? `Backup restored: ${describeContents(restored)}.` : 'Backup restored.')
      return
    }
    await access.setup(chosen, baseCurrency.value)
    password.value = confirmPassword.value = ''
    await router.replace('/')
  } catch (e) {
    submitError.value = accessErrorText(e)
  } finally {
    submitting.value = false
  }
}

async function finish() {
  triedSubmit.value = true
  submitError.value = null
  if (passwordProblem.value || mismatch.value || preview.value) return
  await complete(password.value)
}

/** Use Cuneva without an admin password, after a warning. One can be set later in Settings. */
async function skipPassword() {
  submitError.value = null
  if (preview.value) return
  const ok = await confirm({
    title: 'Continue without a password?',
    description: NO_PASSWORD_WARNING,
    confirmLabel: 'Continue without a password',
    cancelLabel: 'Set a password',
    destructive: true,
  })
  if (ok) await complete(null)
}
</script>

<template>
  <div class="w-full max-w-md space-y-6">
    <div class="flex flex-col items-center gap-3 text-center">
      <AppLogo :size="56" />
      <h1 class="text-2xl font-semibold">Set up Cuneva</h1>
      <p class="text-muted-foreground text-sm">Your records stay on this device, in a file you own.</p>
    </div>

    <ol class="flex items-center justify-center gap-2 text-xs" aria-label="Setup steps">
      <li
        v-for="(label, i) in STEPS"
        :key="label"
        class="flex items-center gap-2"
        :aria-current="i === step ? 'step' : undefined"
      >
        <span
          class="flex size-6 items-center justify-center rounded-full border font-medium"
          :class="i <= step ? 'bg-primary text-primary-foreground border-primary' : 'text-muted-foreground'"
          aria-hidden="true"
        >
          {{ i + 1 }}
        </span>
        <span :class="i === step ? 'font-medium' : 'text-muted-foreground'">{{ label }}</span>
        <span v-if="i < STEPS.length - 1" class="bg-border h-px w-4" aria-hidden="true" />
      </li>
    </ol>

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertTitle>Browser preview</AlertTitle>
      <AlertDescription>The app lock works only in the Cuneva app. You can look at these screens here, but nothing is saved.</AlertDescription>
    </Alert>
    <Alert v-if="access.details?.damagedFileMoved">
      <CircleAlertIcon aria-hidden="true" />
      <AlertTitle>The lock settings could not be read</AlertTitle>
      <AlertDescription>They were set aside. Set a new admin password to continue; your records are unchanged.</AlertDescription>
    </Alert>

    <!-- Step 1: create or restore -->
    <Card v-if="step === 0">
      <CardHeader>
        <CardTitle class="text-base">How do you want to start?</CardTitle>
        <CardDescription v-if="existingData">This device already has records. Setup keeps them.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-3">
        <Button class="h-auto w-full justify-start gap-3 py-3 text-left whitespace-normal" @click="start('create')">
          <FilePlus2Icon class="size-5 shrink-0" aria-hidden="true" />
          <span>
            <span class="block font-medium">{{ existingData ? 'Continue with the records on this device' : 'Start fresh' }}</span>
            <span class="block text-xs">Choose a currency and, if you like, an admin password.</span>
          </span>
        </Button>
        <Button
          variant="outline"
          class="h-auto w-full justify-start gap-3 py-3 text-left whitespace-normal"
          :disabled="preview"
          @click="start('restore')"
        >
          <ArchiveRestoreIcon class="size-5 shrink-0" aria-hidden="true" />
          <span>
            <span class="block font-medium">Restore from a backup</span>
            <span class="text-muted-foreground block text-xs">
              {{ existingData ? 'Replaces the records on this device. ' : '' }}Choose a .cunevabak file and set a new admin password.
            </span>
          </span>
        </Button>
      </CardContent>
    </Card>

    <!-- Step 2 (restore): choose the backup -->
    <Card v-else-if="step === 1 && mode === 'restore'">
      <CardHeader>
        <CardTitle class="text-base">Choose a backup</CardTitle>
        <CardDescription>Pick a .cunevabak file. It is checked before anything changes.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-4">
        <Button variant="outline" class="w-full" :disabled="choosing" @click="chooseBackup">
          <Spinner v-if="choosing" class="size-4" />
          <FolderOpenIcon v-else aria-hidden="true" />
          {{ summary ? 'Choose another file' : 'Choose a backup file' }}
        </Button>
        <Alert v-if="chooseError" variant="destructive">
          <CircleAlertIcon aria-hidden="true" />
          <AlertTitle>This file cannot be restored</AlertTitle>
          <AlertDescription>{{ chooseError }}</AlertDescription>
        </Alert>
        <form v-if="encrypted && !summary" class="space-y-2" novalidate @submit.prevent="openBackup">
          <p class="flex items-center gap-2 text-sm font-medium">
            <LockIcon class="size-4" aria-hidden="true" /> This backup is encrypted.
          </p>
          <Label for="setup-backup-password">Backup password</Label>
          <PasswordInput
            id="setup-backup-password"
            v-model="backupPassword"
            :disabled="opening"
            :aria-invalid="openError ? true : undefined"
            :aria-describedby="openError ? 'setup-open-error' : 'setup-open-hint'"
          />
          <p v-if="openError" id="setup-open-error" class="text-destructive text-sm" role="alert">{{ openError }}</p>
          <p v-else id="setup-open-hint" class="text-muted-foreground text-sm">
            The password chosen when backups were encrypted, not the admin password.
          </p>
          <Button type="submit" class="w-full" :disabled="!backupPassword || opening">
            <Spinner v-if="opening" class="size-4" />
            Open backup
          </Button>
        </form>
        <dl v-if="summary" class="bg-muted/50 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1 rounded-md p-3 text-sm" aria-label="Backup contents">
          <dt class="text-muted-foreground">Made</dt>
          <dd>{{ formatWhen(summary.createdAt) }}</dd>
          <dt class="text-muted-foreground">Contains</dt>
          <dd>{{ describeContents(summary) }}</dd>
          <dt class="text-muted-foreground">Size</dt>
          <dd>{{ formatBytes(summary.sizeBytes) }}</dd>
          <dt class="text-muted-foreground">App version</dt>
          <dd>{{ summary.appVersion }}</dd>
          <dt class="text-muted-foreground">Encrypted</dt>
          <dd>{{ summary.encrypted ? 'Yes' : 'No' }}</dd>
        </dl>
        <template v-if="summary && existingData">
          <Alert variant="destructive">
            <ShieldAlertIcon aria-hidden="true" />
            <AlertTitle>This replaces everything</AlertTitle>
            <AlertDescription>
              All records saved in Cuneva on this device are replaced by this backup. Nothing is merged. A safety backup of them is kept on this
              device first.
            </AlertDescription>
          </Alert>
          <div class="flex items-start gap-3">
            <Checkbox id="replace-understood" v-model="replaceUnderstood" class="mt-0.5" />
            <Label for="replace-understood" class="leading-snug font-normal">
              I understand that everything in Cuneva on this device is replaced.
            </Label>
          </div>
        </template>
        <div class="flex justify-between gap-2">
          <Button variant="ghost" @click="step = 0"><ArrowLeftIcon aria-hidden="true" /> Back</Button>
          <Button :disabled="!summary || choosing || (existingData && !replaceUnderstood)" @click="step = 2">Next <ArrowRightIcon aria-hidden="true" /></Button>
        </div>
      </CardContent>
    </Card>

    <!-- Step 2: base currency -->
    <Card v-else-if="step === 1">
      <CardHeader>
        <CardTitle class="text-base">Base currency</CardTitle>
        <CardDescription>Reports and net worth are shown in this currency. You can switch on more currencies later.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-4">
        <div v-if="loading" class="text-muted-foreground flex items-center gap-2 text-sm" role="status">
          <Spinner class="size-4" /> Loading currencies…
        </div>
        <Alert v-else-if="loadError" variant="destructive">
          <CircleAlertIcon aria-hidden="true" />
          <AlertTitle>Currencies could not be loaded</AlertTitle>
          <AlertDescription>
            {{ loadError }}
            <Button variant="outline" size="sm" class="mt-2" @click="load">Try again</Button>
          </AlertDescription>
        </Alert>
        <div v-else class="space-y-2">
          <Label for="base-currency">Currency</Label>
          <NativeSelect id="base-currency" v-model="baseCurrency" class="h-11 w-full">
            <NativeSelectOption v-for="c in sortedCurrencies" :key="c.code" :value="c.code">{{ c.code }} — {{ c.name }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div class="flex justify-between gap-2">
          <Button variant="ghost" @click="step = 0"><ArrowLeftIcon aria-hidden="true" /> Back</Button>
          <Button :disabled="loading || !!loadError" @click="step = 2">Next <ArrowRightIcon aria-hidden="true" /></Button>
        </div>
      </CardContent>
    </Card>

    <!-- Step 3: admin password -->
    <Card v-else>
      <CardHeader>
        <CardTitle class="flex items-center gap-2 text-base">
          <KeyRoundIcon class="size-4" aria-hidden="true" />
          Admin password
        </CardTitle>
        <CardDescription v-if="mode === 'restore'">
          Backups never hold the admin password, so set a new one for this device. It locks the app; it does not encrypt your data.
        </CardDescription>
        <CardDescription v-else>
          It locks the app on this device. It does not encrypt your data, and it is never stored in a backup. If you forget it,
          reinstall the app and restore a backup to set a new one.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form class="space-y-4" novalidate @submit.prevent="finish">
          <div class="space-y-2">
            <Label for="new-password">Password</Label>
            <PasswordInput
              id="new-password"
              v-model="password"
              autocomplete="new-password"
              :aria-invalid="showPasswordProblem || undefined"
              aria-describedby="new-password-hint"
            />
            <p id="new-password-hint" class="text-sm" :class="showPasswordProblem ? 'text-destructive' : 'text-muted-foreground'">
              {{ showPasswordProblem ? passwordProblem : 'At least 8 characters. A short sentence is easy to remember.' }}
            </p>
          </div>
          <div class="space-y-2">
            <Label for="confirm-password">Repeat the password</Label>
            <PasswordInput
              id="confirm-password"
              v-model="confirmPassword"
              autocomplete="new-password"
              :aria-invalid="showMismatch || undefined"
              :aria-describedby="showMismatch ? 'confirm-password-error' : undefined"
            />
            <p v-if="showMismatch" id="confirm-password-error" class="text-destructive text-sm">The passwords do not match.</p>
          </div>
          <p v-if="submitError" class="text-destructive text-sm" role="alert">{{ submitError }}</p>
          <div class="flex justify-between gap-2">
            <Button type="button" variant="ghost" :disabled="submitting" @click="step = 1"><ArrowLeftIcon aria-hidden="true" /> Back</Button>
            <Button type="submit" :disabled="submitting || preview">
              <Spinner v-if="submitting" class="size-4" />
              {{ mode === 'restore' ? 'Restore and finish' : 'Finish setup' }}
            </Button>
          </div>
          <div class="border-t pt-4 text-center">
            <Button type="button" variant="link" class="text-muted-foreground h-auto p-0" :disabled="submitting || preview" @click="skipPassword">
              Skip for now
            </Button>
            <p class="text-muted-foreground mt-1 text-xs">Use Cuneva without a password. You can set one later in Settings.</p>
          </div>
        </form>
      </CardContent>
    </Card>
  </div>
</template>
