<script setup lang="ts">
import { InfoIcon, LockKeyholeOpenIcon } from '@lucide/vue'
import { useIntervalFn } from '@vueuse/core'
import { computed, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import PasswordInput from '@/components/shared/PasswordInput.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Spinner } from '@/components/ui/spinner'
import { accessErrorKind, accessErrorText } from '@/services/access'
import { useAccessStore } from '@/stores/access'

const access = useAccessStore()
const router = useRouter()
const preview = computed(() => access.status === 'inactive')

const password = ref('')
const submitting = ref(false)
const error = ref<string | null>(null)
const form = useTemplateRef<HTMLFormElement>('form')

// Countdown while repeated wrong passwords make the next try wait.
const waitSeconds = ref(access.retryAfterSeconds)
watch(
  () => access.retryAfterSeconds,
  (s) => (waitSeconds.value = s),
)
useIntervalFn(() => {
  if (waitSeconds.value > 0) waitSeconds.value--
}, 1000)

const failedAttempts = computed(() => access.details?.failedAttempts ?? 0)

onMounted(() => form.value?.querySelector('input')?.focus())

async function submit() {
  if (!password.value || submitting.value || waitSeconds.value > 0 || preview.value) return
  submitting.value = true
  error.value = null
  try {
    await access.unlock(password.value)
    password.value = ''
    await router.replace('/')
  } catch (e) {
    // The countdown shows the wait, so a retry-later error needs no extra message.
    error.value = accessErrorKind(e) === 'retry-later' ? null : accessErrorText(e)
    password.value = ''
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div class="w-full max-w-md space-y-6">
    <div class="flex flex-col items-center gap-3 text-center">
      <AppLogo :size="56" />
      <h1 class="text-2xl font-semibold">Cuneva is locked</h1>
      <p class="text-muted-foreground text-sm">Enter the admin password to open your records.</p>
    </div>

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertTitle>Browser preview</AlertTitle>
      <AlertDescription>The app lock works only in the Android app. This preview has no password.</AlertDescription>
    </Alert>

    <Card>
      <CardContent>
        <form ref="form" class="space-y-4" novalidate @submit.prevent="submit">
          <div class="space-y-2">
            <Label for="unlock-password">Admin password</Label>
            <PasswordInput
              id="unlock-password"
              v-model="password"
              autocomplete="current-password"
              :aria-invalid="error ? true : undefined"
              :aria-describedby="error ? 'unlock-error' : undefined"
            />
          </div>
          <p v-if="error" id="unlock-error" class="text-destructive text-sm" role="alert">
            {{ error }}
            <template v-if="failedAttempts > 0 && failedAttempts < 5">
              {{ 5 - failedAttempts }} more {{ 5 - failedAttempts === 1 ? 'try' : 'tries' }} before each try has to wait.
            </template>
          </p>
          <p v-if="waitSeconds > 0" class="text-sm" role="status" aria-live="polite">
            Too many wrong passwords. Try again in <span class="font-medium tabular-nums">{{ waitSeconds }} s</span>.
          </p>
          <Button type="submit" class="h-11 w-full" :disabled="!password || submitting || waitSeconds > 0 || preview">
            <Spinner v-if="submitting" class="size-4" />
            <LockKeyholeOpenIcon v-else aria-hidden="true" />
            Unlock
          </Button>
        </form>
      </CardContent>
    </Card>

    <p class="text-muted-foreground text-center text-sm">
      Forgot the password? Reinstall the app and restore a backup; that sets a new password. Records made since that backup are lost.
    </p>
  </div>
</template>
