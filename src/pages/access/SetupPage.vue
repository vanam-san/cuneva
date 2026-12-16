<script setup lang="ts">
import { ArchiveRestoreIcon, ArrowLeftIcon, ArrowRightIcon, CircleAlertIcon, FilePlus2Icon, InfoIcon, KeyRoundIcon } from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import PasswordInput from '@/components/shared/PasswordInput.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Spinner } from '@/components/ui/spinner'
import { accessApi, accessErrorText, newPasswordProblem, normalizePassword } from '@/services/access'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type Currency } from '@/services/ledger'
import { useAccessStore } from '@/stores/access'

const access = useAccessStore()
const router = useRouter()
const preview = computed(() => access.status === 'inactive')

const STEPS = ['Start', 'Currency', 'Password'] as const
const step = ref(0)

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

async function finish() {
  triedSubmit.value = true
  submitError.value = null
  if (passwordProblem.value || mismatch.value || preview.value) return
  submitting.value = true
  try {
    await access.setup(password.value, baseCurrency.value)
    password.value = confirmPassword.value = ''
    await router.replace('/')
  } catch (e) {
    submitError.value = accessErrorText(e)
  } finally {
    submitting.value = false
  }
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
      <AlertDescription>The app lock works only in the Android app. You can look at these screens here, but nothing is saved.</AlertDescription>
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
        <Button class="h-auto w-full justify-start gap-3 py-3 text-left whitespace-normal" @click="step = 1">
          <FilePlus2Icon class="size-5 shrink-0" aria-hidden="true" />
          <span>
            <span class="block font-medium">{{ existingData ? 'Continue with the records on this device' : 'Start fresh' }}</span>
            <span class="block text-xs opacity-80">Choose a currency and an admin password.</span>
          </span>
        </Button>
        <Button variant="outline" class="h-auto w-full justify-start gap-3 py-3 text-left whitespace-normal" disabled aria-describedby="restore-later">
          <ArchiveRestoreIcon class="size-5 shrink-0" aria-hidden="true" />
          <span>
            <span class="block font-medium">Restore from a backup</span>
            <span id="restore-later" class="text-muted-foreground block text-xs">Coming in Phase 4: restore a .cunevabak file and set a new password.</span>
          </span>
        </Button>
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
        <CardDescription>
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
              Finish setup
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  </div>
</template>
