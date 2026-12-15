<script setup lang="ts">
import { toTypedSchema } from '@vee-validate/zod'
import { FileTextIcon, PlusIcon, Trash2Icon } from '@lucide/vue'
import { useFieldArray, useForm } from 'vee-validate'
import { ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import PasswordInput from '@/components/forms/PasswordInput.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { checkoutSchema, inviteSchema, isUsernameAvailable, registrationSchema } from '@/data/formSchemas'

const lastSubmitted = ref<{ form: string; values: unknown } | null>(null)
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

// 1. Registration: cross-field + async validation
const reg = useForm({ validationSchema: toTypedSchema(registrationSchema), initialValues: { terms: undefined } })
const [regUser, regUserAttrs] = reg.defineField('username')
const [regEmail, regEmailAttrs] = reg.defineField('email')
const [regPw, regPwAttrs] = reg.defineField('password')
const [regPw2, regPw2Attrs] = reg.defineField('confirmPassword')
const [regTerms] = reg.defineField('terms')
const checking = ref(false)
const usernameTaken = ref(false)
let checkToken = 0
watch(regUser, async (name) => {
  usernameTaken.value = false
  if (!name || name.length < 3) return
  const token = ++checkToken
  checking.value = true
  const ok = await isUsernameAvailable(name)
  if (token !== checkToken) return
  checking.value = false
  usernameTaken.value = !ok
})
const submitRegistration = reg.handleSubmit(async (values) => {
  if (usernameTaken.value) return reg.setFieldError('username', 'That username is taken')
  await sleep(600)
  lastSubmitted.value = { form: 'Registration', values: { ...values, password: '••••', confirmPassword: '••••' } }
  toast.success(`Account “${values.username}” created (demo)`)
  reg.resetForm()
})

// 2. Checkout: conditional fields
const co = useForm({ validationSchema: toTypedSchema(checkoutSchema), initialValues: { delivery: 'standard', gift: false, country: '' } })
const [coName, coNameAttrs] = co.defineField('fullName')
const [coCountry] = co.defineField('country')
const [coPostal, coPostalAttrs] = co.defineField('postalCode')
const [coDelivery] = co.defineField('delivery')
const [coAddress, coAddressAttrs] = co.defineField('address')
const [coStore] = co.defineField('pickupStore')
const [coGift] = co.defineField('gift')
const [coGiftMsg, coGiftMsgAttrs] = co.defineField('giftMessage')
const submitCheckout = co.handleSubmit(async (values) => {
  await sleep(600)
  lastSubmitted.value = { form: 'Checkout', values }
  toast.success('Order placed (demo — nothing was charged)')
  co.resetForm()
})

// 3. Team invite: dynamic field array
const inv = useForm({ validationSchema: toTypedSchema(inviteSchema), initialValues: { team: '', members: [{ email: '', role: 'viewer' as const }] } })
const [invTeam, invTeamAttrs] = inv.defineField('team')
const { fields: members, push: addMember, remove: removeMember } = useFieldArray<{ email: string; role: 'viewer' | 'editor' | 'admin' }>('members')
const submitInvite = inv.handleSubmit(async (values) => {
  await sleep(600)
  lastSubmitted.value = { form: 'Team invite', values }
  toast.success(`Invited ${values.members.length} member(s) to ${values.team} (demo)`)
  inv.resetForm()
})
const memberError = (i: number, key: 'email' | 'role') => (inv.errors.value as Record<string, string | undefined>)[`members[${i}].${key}`]
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Forms Playground" description="VeeValidate + Zod forms: cross-field, async, conditional and dynamic validation." :icon="FileTextIcon" />

    <div class="grid gap-6 lg:grid-cols-2">
      <!-- Registration -->
      <Card>
        <CardHeader>
          <CardTitle>Registration</CardTitle>
          <CardDescription>Async username check (try “admin”) and matching passwords.</CardDescription>
        </CardHeader>
        <form novalidate @submit="submitRegistration">
          <CardContent class="space-y-4">
            <Field :data-invalid="!!(reg.errors.value.username || usernameTaken) || undefined">
              <FieldLabel for="reg-user">Username</FieldLabel>
              <div class="relative">
                <Input id="reg-user" v-model="regUser" v-bind="regUserAttrs" autocomplete="username" :aria-invalid="!!reg.errors.value.username || usernameTaken" />
                <Spinner v-if="checking" class="text-muted-foreground absolute top-2.5 right-3" />
              </div>
              <FieldError v-if="reg.errors.value.username">{{ reg.errors.value.username }}</FieldError>
              <FieldError v-else-if="usernameTaken">That username is taken</FieldError>
              <FieldDescription v-else-if="regUser && regUser.length >= 3 && !checking" class="text-success">Available</FieldDescription>
            </Field>
            <Field :data-invalid="!!reg.errors.value.email || undefined">
              <FieldLabel for="reg-email">Email</FieldLabel>
              <Input id="reg-email" v-model="regEmail" v-bind="regEmailAttrs" type="email" autocomplete="email" :aria-invalid="!!reg.errors.value.email" />
              <FieldError v-if="reg.errors.value.email">{{ reg.errors.value.email }}</FieldError>
            </Field>
            <div class="grid gap-4 sm:grid-cols-2">
              <Field :data-invalid="!!reg.errors.value.password || undefined">
                <FieldLabel for="reg-pw">Password</FieldLabel>
                <PasswordInput id="reg-pw" v-model="regPw" v-bind="regPwAttrs" autocomplete="new-password" :aria-invalid="!!reg.errors.value.password" />
                <FieldError v-if="reg.errors.value.password">{{ reg.errors.value.password }}</FieldError>
              </Field>
              <Field :data-invalid="!!reg.errors.value.confirmPassword || undefined">
                <FieldLabel for="reg-pw2">Confirm password</FieldLabel>
                <PasswordInput id="reg-pw2" v-model="regPw2" v-bind="regPw2Attrs" autocomplete="new-password" :aria-invalid="!!reg.errors.value.confirmPassword" />
                <FieldError v-if="reg.errors.value.confirmPassword">{{ reg.errors.value.confirmPassword }}</FieldError>
              </Field>
            </div>
            <Field orientation="horizontal" :data-invalid="!!reg.errors.value.terms || undefined">
              <Checkbox id="reg-terms" :model-value="regTerms === true" @update:model-value="(v) => (regTerms = v === true ? true : undefined)" />
              <FieldLabel for="reg-terms" class="font-normal">I accept the terms (demo)</FieldLabel>
            </Field>
            <FieldError v-if="reg.errors.value.terms">{{ reg.errors.value.terms }}</FieldError>
          </CardContent>
          <CardFooter class="gap-2 pt-6">
            <Button type="submit" :disabled="reg.isSubmitting.value || checking"><Spinner v-if="reg.isSubmitting.value" /> Create account</Button>
            <Button type="button" variant="ghost" @click="reg.resetForm()">Reset</Button>
          </CardFooter>
        </form>
      </Card>

      <!-- Checkout -->
      <Card>
        <CardHeader>
          <CardTitle>Checkout</CardTitle>
          <CardDescription>Fields appear and validate based on earlier choices.</CardDescription>
        </CardHeader>
        <form novalidate @submit="submitCheckout">
          <CardContent class="space-y-4">
            <Field :data-invalid="!!co.errors.value.fullName || undefined">
              <FieldLabel for="co-name">Full name</FieldLabel>
              <Input id="co-name" v-model="coName" v-bind="coNameAttrs" autocomplete="name" />
              <FieldError v-if="co.errors.value.fullName">{{ co.errors.value.fullName }}</FieldError>
            </Field>
            <div class="grid gap-4 sm:grid-cols-2">
              <Field :data-invalid="!!co.errors.value.country || undefined">
                <FieldLabel for="co-country">Country</FieldLabel>
                <Select v-model="coCountry">
                  <SelectTrigger id="co-country" class="w-full"><SelectValue placeholder="Select" /></SelectTrigger>
                  <SelectContent>
                    <SelectItem v-for="c in ['Germany', 'India', 'Japan', 'United Kingdom', 'United States']" :key="c" :value="c">{{ c }}</SelectItem>
                  </SelectContent>
                </Select>
                <FieldError v-if="co.errors.value.country">{{ co.errors.value.country }}</FieldError>
              </Field>
              <Field :data-invalid="!!co.errors.value.postalCode || undefined">
                <FieldLabel for="co-postal">Postal code</FieldLabel>
                <Input id="co-postal" v-model="coPostal" v-bind="coPostalAttrs" autocomplete="postal-code" />
                <FieldError v-if="co.errors.value.postalCode">{{ co.errors.value.postalCode }}</FieldError>
              </Field>
            </div>
            <div class="space-y-2">
              <Label>Delivery</Label>
              <RadioGroup v-model="coDelivery" class="grid grid-cols-3 gap-2" aria-label="Delivery">
                <Label v-for="d in ['standard', 'express', 'pickup']" :key="d" :for="`co-${d}`" class="has-[[data-state=checked]]:border-primary flex cursor-pointer items-center gap-2 rounded-lg border p-2.5 capitalize">
                  <RadioGroupItem :id="`co-${d}`" :value="d" /> {{ d }}
                </Label>
              </RadioGroup>
            </div>
            <Field v-if="coDelivery !== 'pickup'" :data-invalid="!!co.errors.value.address || undefined">
              <FieldLabel for="co-address">Street address</FieldLabel>
              <Input id="co-address" v-model="coAddress" v-bind="coAddressAttrs" autocomplete="street-address" />
              <FieldError v-if="co.errors.value.address">{{ co.errors.value.address }}</FieldError>
            </Field>
            <Field v-else :data-invalid="!!co.errors.value.pickupStore || undefined">
              <FieldLabel for="co-store">Pickup store</FieldLabel>
              <Select v-model="coStore">
                <SelectTrigger id="co-store" class="w-full"><SelectValue placeholder="Choose a store" /></SelectTrigger>
                <SelectContent>
                  <SelectItem v-for="s in ['Downtown', 'Riverside', 'Airport']" :key="s" :value="s">{{ s }}</SelectItem>
                </SelectContent>
              </Select>
              <FieldError v-if="co.errors.value.pickupStore">{{ co.errors.value.pickupStore }}</FieldError>
            </Field>
            <div class="flex items-center justify-between"><Label for="co-gift">This is a gift</Label><Switch id="co-gift" v-model="coGift" /></div>
            <Field v-if="coGift" :data-invalid="!!co.errors.value.giftMessage || undefined">
              <FieldLabel for="co-msg">Gift message</FieldLabel>
              <Textarea id="co-msg" v-model="coGiftMsg" v-bind="coGiftMsgAttrs" />
              <FieldDescription>{{ coGiftMsg?.length ?? 0 }}/140</FieldDescription>
              <FieldError v-if="co.errors.value.giftMessage">{{ co.errors.value.giftMessage }}</FieldError>
            </Field>
          </CardContent>
          <CardFooter class="gap-2 pt-6">
            <Button type="submit" :disabled="co.isSubmitting.value"><Spinner v-if="co.isSubmitting.value" /> Place order</Button>
            <Button type="button" variant="ghost" @click="co.resetForm()">Reset</Button>
          </CardFooter>
        </form>
      </Card>

      <!-- Team invite -->
      <Card>
        <CardHeader>
          <CardTitle>Team invite</CardTitle>
          <CardDescription>Dynamic rows with per-row and whole-list validation.</CardDescription>
        </CardHeader>
        <form novalidate @submit="submitInvite">
          <CardContent class="space-y-4">
            <Field :data-invalid="!!inv.errors.value.team || undefined">
              <FieldLabel for="inv-team">Team name</FieldLabel>
              <Input id="inv-team" v-model="invTeam" v-bind="invTeamAttrs" />
              <FieldError v-if="inv.errors.value.team">{{ inv.errors.value.team }}</FieldError>
            </Field>
            <fieldset class="space-y-2">
              <legend class="mb-2 text-sm font-medium">Members</legend>
              <div v-for="(m, i) in members" :key="m.key" class="flex items-start gap-2">
                <div class="flex-1">
                  <Input v-model="m.value.email" type="email" :placeholder="`member${i + 1}@example.com`" :aria-label="`Member ${i + 1} email`" :aria-invalid="!!memberError(i, 'email')" />
                  <p v-if="memberError(i, 'email')" class="text-destructive mt-1 text-xs">{{ memberError(i, 'email') }}</p>
                </div>
                <Select v-model="m.value.role">
                  <SelectTrigger class="w-28" :aria-label="`Member ${i + 1} role`"><SelectValue /></SelectTrigger>
                  <SelectContent>
                    <SelectItem v-for="r in ['viewer', 'editor', 'admin']" :key="r" :value="r" class="capitalize">{{ r }}</SelectItem>
                  </SelectContent>
                </Select>
                <Button type="button" variant="ghost" size="icon" :aria-label="`Remove member ${i + 1}`" :disabled="members.length === 1" @click="removeMember(i)"><Trash2Icon /></Button>
              </div>
              <p v-if="inv.errors.value.members" class="text-destructive text-sm">{{ inv.errors.value.members }}</p>
              <Button type="button" variant="outline" size="sm" :disabled="members.length >= 8" @click="addMember({ email: '', role: 'viewer' })"><PlusIcon /> Add member</Button>
            </fieldset>
          </CardContent>
          <CardFooter class="gap-2 pt-6">
            <Button type="submit" :disabled="inv.isSubmitting.value"><Spinner v-if="inv.isSubmitting.value" /> Send invites</Button>
            <Button type="button" variant="ghost" @click="inv.resetForm()">Reset</Button>
          </CardFooter>
        </form>
      </Card>

      <!-- Output -->
      <Card>
        <CardHeader>
          <CardTitle>Last submission</CardTitle>
          <CardDescription>Validated values exactly as the schema returns them.</CardDescription>
        </CardHeader>
        <CardContent>
          <pre v-if="lastSubmitted" tabindex="0" role="region" aria-label="Submitted values" class="bg-muted max-h-96 overflow-auto rounded-lg p-3 text-xs focus-visible:ring-ring/50 outline-none focus-visible:ring-[3px]"><span class="font-semibold">{{ lastSubmitted.form }}</span>
{{ JSON.stringify(lastSubmitted.values, null, 2) }}</pre>
          <p v-else class="text-muted-foreground text-sm">Submit any form to see its parsed output here.</p>
        </CardContent>
      </Card>
    </div>
  </div>
</template>
