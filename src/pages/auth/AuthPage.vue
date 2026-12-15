<script setup lang="ts">
import { toTypedSchema } from '@vee-validate/zod'
import { KeyRoundIcon, MailCheckIcon, ShieldAlertIcon } from '@lucide/vue'
import { useForm } from 'vee-validate'
import { computed, ref, watch } from 'vue'
import { RouterLink, useRouter } from 'vue-router'
import { toast } from 'vue-sonner'
import type { ZodTypeAny } from 'zod'
import PasswordInput from '@/components/forms/PasswordInput.vue'
import AppLogo from '@/components/shared/AppLogo.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Field, FieldError, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Spinner } from '@/components/ui/spinner'
import { Textarea } from '@/components/ui/textarea'
import { forgotSchema, loginSchema, profileSchema, registrationSchema, resetPasswordSchema } from '@/data/formSchemas'
import { formatDate } from '@/lib/format'
import { useSessionStore } from '@/stores/session'

const props = defineProps<{ slug?: string }>()
const router = useRouter()
const session = useSessionStore()
const mode = computed(() => props.slug ?? 'login')

const META: Record<string, { title: string; description: string; schema: ZodTypeAny; submit: string }> = {
  login: { title: 'Sign in', description: 'Any valid email and a password of 8+ characters works.', schema: loginSchema, submit: 'Sign in' },
  register: { title: 'Create an account', description: 'Demo registration: nothing leaves this device.', schema: registrationSchema, submit: 'Create account' },
  'forgot-password': { title: 'Forgot password', description: 'We will pretend to email you a reset link.', schema: forgotSchema, submit: 'Send reset link' },
  'reset-password': { title: 'Choose a new password', description: 'Shown after following a reset link.', schema: resetPasswordSchema, submit: 'Update password' },
  profile: { title: 'Profile', description: 'Details for the demo session.', schema: profileSchema, submit: 'Save profile' },
}
const meta = computed(() => META[mode.value] ?? META.login!)

// One form instance per mode, recreated when the route slug changes.
const formKey = ref(0)
const { errors, handleSubmit, isSubmitting, resetForm, defineField } = useForm({ validationSchema: computed(() => toTypedSchema(meta.value.schema)) })
const fields = {
  name: defineField('name'),
  email: defineField('email'),
  password: defineField('password'),
  confirmPassword: defineField('confirmPassword'),
  username: defineField('username'),
  bio: defineField('bio'),
  remember: defineField('remember'),
  terms: defineField('terms'),
}
const err = (k: string) => (errors.value as Record<string, string | undefined>)[k]
const sent = ref(false)

function prefill() {
  sent.value = false
  const user = session.session.user
  resetForm({ values: mode.value === 'profile' && user ? { name: user.name, email: user.email, bio: user.bio ?? '' } : mode.value === 'login' ? { remember: true } : {} })
  formKey.value++
}
watch(mode, prefill, { immediate: true })

const onSubmit = handleSubmit(async (values: Record<string, unknown>) => {
  await new Promise((r) => setTimeout(r, 700))
  switch (mode.value) {
    case 'login':
      session.signIn(String(values.email))
      toast.success('Signed in (demo)')
      router.push('/')
      break
    case 'register':
      session.signIn(String(values.email), String(values.username))
      toast.success(`Welcome, ${values.username}!`)
      router.push('/')
      break
    case 'forgot-password':
      sent.value = true
      break
    case 'reset-password':
      toast.success('Password updated (demo)')
      router.push('/auth/login')
      break
    case 'profile':
      session.updateProfile({ name: String(values.name), email: String(values.email), bio: (values.bio as string) || undefined })
      toast.success('Profile saved')
      break
  }
})

const initials = computed(() => (session.session.user?.name ?? '?').split(/\s+/).map((p) => p[0]).join('').slice(0, 2).toUpperCase())
</script>

<template>
  <div class="flex min-h-full w-full items-start justify-center p-4 sm:items-center sm:p-8">
    <div class="w-full max-w-md space-y-4">
      <div class="flex justify-center"><AppLogo /></div>

      <Alert>
        <ShieldAlertIcon />
        <AlertDescription>Demonstration only. No credentials are checked, sent or stored.</AlertDescription>
      </Alert>

      <Card v-if="mode === 'profile' && !session.signedIn">
        <CardHeader><CardTitle>You're signed out</CardTitle><CardDescription>Sign in to view the demo profile.</CardDescription></CardHeader>
        <CardFooter><Button as-child><RouterLink to="/auth/login">Sign in</RouterLink></Button></CardFooter>
      </Card>

      <Card v-else-if="sent">
        <CardHeader class="items-center text-center">
          <MailCheckIcon class="text-primary mx-auto size-10" />
          <CardTitle>Check your inbox</CardTitle>
          <CardDescription>If an account exists, a reset link is on its way. (Nothing was actually sent.)</CardDescription>
        </CardHeader>
        <CardFooter class="flex-col gap-2">
          <Button class="w-full" as-child><RouterLink to="/auth/reset-password">Open the reset link (demo)</RouterLink></Button>
          <Button variant="ghost" class="w-full" as-child><RouterLink to="/auth/login">Back to sign in</RouterLink></Button>
        </CardFooter>
      </Card>

      <Card v-else :key="formKey">
        <CardHeader>
          <div v-if="mode === 'profile'" class="mb-2 flex items-center gap-3">
            <Avatar class="size-12"><AvatarFallback class="bg-primary/15 text-primary font-semibold">{{ initials }}</AvatarFallback></Avatar>
            <p v-if="session.session.signedInAt" class="text-muted-foreground text-xs">Signed in {{ formatDate(session.session.signedInAt, { dateStyle: 'medium', timeStyle: 'short' }) }}</p>
          </div>
          <CardTitle class="flex items-center gap-2"><KeyRoundIcon v-if="mode !== 'profile'" class="size-5" />{{ meta.title }}</CardTitle>
          <CardDescription>{{ meta.description }}</CardDescription>
        </CardHeader>
        <form novalidate @submit="onSubmit">
          <CardContent class="space-y-4">
            <Field v-if="mode === 'profile'" :data-invalid="!!err('name') || undefined">
              <FieldLabel for="a-name">Name</FieldLabel>
              <Input id="a-name" v-model="fields.name[0].value" v-bind="fields.name[1].value" autocomplete="name" />
              <FieldError v-if="err('name')">{{ err('name') }}</FieldError>
            </Field>
            <Field v-if="mode === 'register'" :data-invalid="!!err('username') || undefined">
              <FieldLabel for="a-user">Username</FieldLabel>
              <Input id="a-user" v-model="fields.username[0].value" v-bind="fields.username[1].value" autocomplete="username" />
              <FieldError v-if="err('username')">{{ err('username') }}</FieldError>
            </Field>
            <Field v-if="mode !== 'reset-password'" :data-invalid="!!err('email') || undefined">
              <FieldLabel for="a-email">Email</FieldLabel>
              <Input id="a-email" v-model="fields.email[0].value" v-bind="fields.email[1].value" type="email" autocomplete="email" />
              <FieldError v-if="err('email')">{{ err('email') }}</FieldError>
            </Field>
            <Field v-if="['login', 'register', 'reset-password'].includes(mode)" :data-invalid="!!err('password') || undefined">
              <div class="flex items-center justify-between">
                <FieldLabel for="a-pw">{{ mode === 'reset-password' ? 'New password' : 'Password' }}</FieldLabel>
                <RouterLink v-if="mode === 'login'" to="/auth/forgot-password" class="text-primary text-sm underline underline-offset-4">Forgot?</RouterLink>
              </div>
              <PasswordInput id="a-pw" v-model="fields.password[0].value" v-bind="fields.password[1].value" :autocomplete="mode === 'login' ? 'current-password' : 'new-password'" />
              <FieldError v-if="err('password')">{{ err('password') }}</FieldError>
            </Field>
            <Field v-if="mode === 'register' || mode === 'reset-password'" :data-invalid="!!err('confirmPassword') || undefined">
              <FieldLabel for="a-pw2">Confirm password</FieldLabel>
              <PasswordInput id="a-pw2" v-model="fields.confirmPassword[0].value" v-bind="fields.confirmPassword[1].value" autocomplete="new-password" />
              <FieldError v-if="err('confirmPassword')">{{ err('confirmPassword') }}</FieldError>
            </Field>
            <Field v-if="mode === 'profile'" :data-invalid="!!err('bio') || undefined">
              <FieldLabel for="a-bio">Bio</FieldLabel>
              <Textarea id="a-bio" v-model="fields.bio[0].value" v-bind="fields.bio[1].value" maxlength="160" />
              <FieldError v-if="err('bio')">{{ err('bio') }}</FieldError>
            </Field>
            <Field v-if="mode === 'login'" orientation="horizontal">
              <Checkbox id="a-remember" :model-value="fields.remember[0].value !== false" @update:model-value="(v) => (fields.remember[0].value = v === true)" />
              <FieldLabel for="a-remember" class="font-normal">Remember me</FieldLabel>
            </Field>
            <template v-if="mode === 'register'">
              <Field orientation="horizontal" :data-invalid="!!err('terms') || undefined">
                <Checkbox id="a-terms" :model-value="fields.terms[0].value === true" @update:model-value="(v) => (fields.terms[0].value = v === true ? true : undefined)" />
                <FieldLabel for="a-terms" class="font-normal">I accept the terms (demo)</FieldLabel>
              </Field>
              <FieldError v-if="err('terms')">{{ err('terms') }}</FieldError>
            </template>
          </CardContent>
          <CardFooter class="flex-col gap-3 pt-6">
            <Button type="submit" class="w-full" :disabled="isSubmitting"><Spinner v-if="isSubmitting" /> {{ meta.submit }}</Button>
            <p v-if="mode === 'login'" class="text-muted-foreground text-sm">No account? <RouterLink to="/auth/register" class="text-primary underline underline-offset-4">Create one</RouterLink></p>
            <p v-else-if="mode === 'register' || mode === 'forgot-password'" class="text-muted-foreground text-sm">Already registered? <RouterLink to="/auth/login" class="text-primary underline underline-offset-4">Sign in</RouterLink></p>
            <Button v-else-if="mode === 'profile'" type="button" variant="outline" class="w-full" @click="session.signOut(); router.push('/auth/login')">Sign out</Button>
          </CardFooter>
        </form>
      </Card>
    </div>
  </div>
</template>
