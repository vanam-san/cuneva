<script setup lang="ts">
import { toTypedSchema } from '@vee-validate/zod'
import { CheckIcon, ChevronsUpDownIcon } from '@lucide/vue'
import { useForm } from 'vee-validate'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import { z } from 'zod'
import DatePicker from '@/components/forms/DatePicker.vue'
import DateRangePicker from '@/components/forms/DateRangePicker.vue'
import type { DateRangeValue } from '@/lib/dates'
import FileDropzone from '@/components/forms/FileDropzone.vue'
import MultiSelect from '@/components/forms/MultiSelect.vue'
import PasswordInput from '@/components/forms/PasswordInput.vue'
import SearchInput from '@/components/forms/SearchInput.vue'
import DemoBlock from '@/components/showcase/DemoBlock.vue'
import ShowcaseToc from '@/components/showcase/ShowcaseToc.vue'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import {
  Combobox,
  ComboboxAnchor,
  ComboboxEmpty,
  ComboboxGroup,
  ComboboxInput,
  ComboboxItem,
  ComboboxItemIndicator,
  ComboboxList,
  ComboboxTrigger,
} from '@/components/ui/combobox'
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { NumberField, NumberFieldContent, NumberFieldDecrement, NumberFieldIncrement, NumberFieldInput } from '@/components/ui/number-field'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Select, SelectContent, SelectGroup, SelectItem, SelectLabel, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Slider } from '@/components/ui/slider'
import { Stepper, StepperDescription, StepperIndicator, StepperItem, StepperSeparator, StepperTitle, StepperTrigger } from '@/components/ui/stepper'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { formatDate } from '@/lib/format'

const text = ref('')
const textDisabled = ref(false)
const password = ref('')
const strength = computed(() => {
  const p = password.value
  return [p.length >= 8, /[A-Z]/.test(p), /[0-9]/.test(p), /[^A-Za-z0-9]/.test(p)].filter(Boolean).length
})
const quantity = ref(3)
const search = ref('')
const FRUITS = ['Apple', 'Apricot', 'Banana', 'Blueberry', 'Cherry', 'Grape', 'Kiwi', 'Lemon', 'Mango', 'Orange', 'Peach', 'Pear']
const searchResults = computed(() => FRUITS.filter((f) => f.toLowerCase().includes(search.value.toLowerCase())))
const bio = ref('')
const timezone = ref('Europe/Berlin')
const skills = ref<string[]>(['vue', 'rust'])
const SKILLS = ['Vue', 'Rust', 'TypeScript', 'Tauri', 'Tailwind', 'SQLite', 'Kotlin', 'Swift'].map((l) => ({ value: l.toLowerCase(), label: l }))
const frameworks = [
  { value: 'vue', label: 'Vue' },
  { value: 'svelte', label: 'Svelte' },
  { value: 'react', label: 'React' },
  { value: 'solid', label: 'Solid' },
  { value: 'angular', label: 'Angular' },
]
const framework = ref<(typeof frameworks)[number]>()
const date = ref<Date>()
const range = ref<DateRangeValue>({})
const terms = ref(false)
const channels = ref<Record<string, boolean>>({ email: true, sms: false, push: true })
const allChannels = computed<boolean | 'indeterminate'>(() => {
  const v = Object.values(channels.value)
  return v.every(Boolean) ? true : v.some(Boolean) ? 'indeterminate' : false
})
function setAll(on: boolean | 'indeterminate') {
  channels.value = Object.fromEntries(Object.keys(channels.value).map((k) => [k, on === true]))
}
const plan = ref('pro')
const airplane = ref(false)
const wifi = ref(true)
const volume = ref([60])
const price = ref([20, 80])
const files = ref<File[]>([])

// Form validation with VeeValidate + Zod
const schema = toTypedSchema(
  z.object({
    username: z.string().min(3, 'At least 3 characters').max(16, 'At most 16 characters').regex(/^[a-z0-9_]+$/, 'Lowercase letters, numbers and _ only'),
    email: z.string().email('Enter a valid email'),
    age: z.coerce.number({ invalid_type_error: 'Enter a number' }).int().min(18, 'Must be 18 or older').max(120),
  }),
)
const { defineField, errors, handleSubmit, isSubmitting, resetForm, meta } = useForm({ validationSchema: schema })
const [username, usernameAttrs] = defineField('username', { validateOnModelUpdate: true })
const [email, emailAttrs] = defineField('email')
const [age, ageAttrs] = defineField('age')
const onSubmit = handleSubmit(async (values) => {
  await new Promise((r) => setTimeout(r, 800))
  toast.success('Form is valid', { description: JSON.stringify(values) })
  resetForm()
})

// Multi-step
const steps = [
  { step: 1, title: 'Account', description: 'Your details' },
  { step: 2, title: 'Plan', description: 'Choose a plan' },
  { step: 3, title: 'Confirm', description: 'Review' },
]
const step = ref(1)
const wizard = ref({ name: '', plan: 'pro' })
const stepValid = computed(() => (step.value === 1 ? wizard.value.name.trim().length >= 2 : true))
</script>

<template>
  <div class="space-y-6">
    <ShowcaseToc
      :items="['Text input', 'Password input', 'Number input', 'Search input', 'Textarea', 'Select', 'Multi-select', 'Combobox', 'Date picker', 'Date range picker', 'Checkbox', 'Radio group', 'Switch', 'Slider', 'File upload', 'Form validation', 'Multi-step form']"
    />

    <DemoBlock title="Text input">
      <Field class="w-full max-w-sm">
        <FieldLabel for="demo-text">Display name</FieldLabel>
        <Input id="demo-text" v-model="text" placeholder="Ada Lovelace" :disabled="textDisabled" maxlength="40" />
        <FieldDescription>{{ text.length }}/40 characters</FieldDescription>
      </Field>
      <template #controls>
        <div class="flex items-center justify-between"><Label for="t-dis">Disabled</Label><Switch id="t-dis" v-model="textDisabled" /></div>
      </template>
    </DemoBlock>

    <DemoBlock title="Password input" description="Visibility toggle and a strength meter.">
      <Field class="w-full max-w-sm">
        <FieldLabel for="demo-pw">Password</FieldLabel>
        <PasswordInput id="demo-pw" v-model="password" placeholder="••••••••" />
        <div class="flex gap-1" aria-hidden="true">
          <span v-for="i in 4" :key="i" class="h-1 flex-1 rounded-full" :class="i <= strength ? (strength < 3 ? 'bg-warning' : 'bg-success') : 'bg-muted'" />
        </div>
        <FieldDescription>Strength: {{ ['empty', 'weak', 'fair', 'good', 'strong'][strength] }}</FieldDescription>
      </Field>
    </DemoBlock>

    <DemoBlock title="Number input">
      <NumberField id="qty" v-model="quantity" :min="0" :max="99" class="w-40">
        <Label for="qty">Quantity</Label>
        <NumberFieldContent>
          <NumberFieldDecrement />
          <NumberFieldInput />
          <NumberFieldIncrement />
        </NumberFieldContent>
      </NumberField>
      <span class="text-muted-foreground text-sm">Value: {{ quantity }}</span>
    </DemoBlock>

    <DemoBlock title="Search input" description="Live filtering with a clear button.">
      <div class="w-full max-w-sm space-y-2">
        <SearchInput v-model="search" placeholder="Search fruit…" aria-label="Search fruit" />
        <p class="text-muted-foreground text-sm">{{ searchResults.length ? searchResults.join(', ') : 'No matches' }}</p>
      </div>
    </DemoBlock>

    <DemoBlock title="Textarea">
      <Field class="w-full max-w-md">
        <FieldLabel for="bio">Bio</FieldLabel>
        <Textarea id="bio" v-model="bio" placeholder="Tell us about yourself" maxlength="200" class="min-h-24" />
        <FieldDescription class="text-right">{{ 200 - bio.length }} characters left</FieldDescription>
      </Field>
    </DemoBlock>

    <DemoBlock title="Select">
      <div class="w-full max-w-xs space-y-1.5">
        <Label for="tz">Time zone</Label>
        <Select v-model="timezone">
          <SelectTrigger id="tz" class="w-full"><SelectValue placeholder="Select a time zone" /></SelectTrigger>
          <SelectContent>
            <SelectGroup>
              <SelectLabel>Europe</SelectLabel>
              <SelectItem value="Europe/London">London</SelectItem>
              <SelectItem value="Europe/Berlin">Berlin</SelectItem>
            </SelectGroup>
            <SelectGroup>
              <SelectLabel>Asia</SelectLabel>
              <SelectItem value="Asia/Kolkata">Kolkata</SelectItem>
              <SelectItem value="Asia/Tokyo">Tokyo</SelectItem>
            </SelectGroup>
            <SelectGroup>
              <SelectLabel>Americas</SelectLabel>
              <SelectItem value="America/New_York">New York</SelectItem>
              <SelectItem value="America/Sao_Paulo" disabled>São Paulo (unavailable)</SelectItem>
            </SelectGroup>
          </SelectContent>
        </Select>
      </div>
    </DemoBlock>

    <DemoBlock title="Multi-select" description="Searchable, removable chips, limited to 4.">
      <div class="w-full max-w-md space-y-1.5">
        <Label for="skills">Skills</Label>
        <MultiSelect id="skills" v-model="skills" :options="SKILLS" :max="4" placeholder="Select skills" />
      </div>
    </DemoBlock>

    <DemoBlock title="Combobox" description="Type to filter, arrow keys to navigate.">
      <div class="w-full max-w-xs space-y-1.5">
        <Label for="fw-input">Framework</Label>
        <Combobox v-model="framework" by="value">
          <ComboboxAnchor as-child>
            <ComboboxTrigger as-child>
              <Button id="fw-input" variant="outline" class="w-full justify-between font-normal">
                {{ framework?.label ?? 'Select framework…' }}
                <ChevronsUpDownIcon class="text-muted-foreground size-4" />
              </Button>
            </ComboboxTrigger>
          </ComboboxAnchor>
          <ComboboxList>
            <div class="relative w-full items-center">
              <ComboboxInput class="h-10 rounded-none border-0 border-b focus-visible:ring-0" placeholder="Search framework…" />
            </div>
            <ComboboxEmpty>No framework found.</ComboboxEmpty>
            <ComboboxGroup>
              <ComboboxItem v-for="f in frameworks" :key="f.value" :value="f">
                {{ f.label }}
                <ComboboxItemIndicator><CheckIcon class="ml-auto size-4" /></ComboboxItemIndicator>
              </ComboboxItem>
            </ComboboxGroup>
          </ComboboxList>
        </Combobox>
      </div>
    </DemoBlock>

    <DemoBlock title="Date picker">
      <div class="w-full max-w-xs space-y-1.5">
        <Label for="dob">Start date</Label>
        <DatePicker id="dob" v-model="date" />
        <p class="text-muted-foreground text-xs">{{ date ? `Selected ${formatDate(date, { dateStyle: 'full' })}` : 'No date selected' }}</p>
      </div>
    </DemoBlock>

    <DemoBlock title="Date range picker">
      <div class="w-full max-w-sm space-y-1.5">
        <Label>Trip dates</Label>
        <DateRangePicker v-model="range" />
        <p v-if="range.start && range.end" class="text-muted-foreground text-xs">
          {{ Math.round((range.end.getTime() - range.start.getTime()) / 86400000) + 1 }} days
        </p>
      </div>
    </DemoBlock>

    <DemoBlock title="Checkbox" description="Including an indeterminate parent.">
      <div class="space-y-3">
        <div class="flex items-center gap-2">
          <Checkbox id="terms" v-model="terms" />
          <Label for="terms">Accept terms and conditions</Label>
        </div>
        <div class="flex items-center gap-2">
          <Checkbox id="all" :model-value="allChannels" @update:model-value="setAll" />
          <Label for="all">All notification channels</Label>
        </div>
        <div class="space-y-2 pl-6">
          <div v-for="(_, key) in channels" :key="key" class="flex items-center gap-2">
            <Checkbox :id="`ch-${key}`" v-model="channels[key]" />
            <Label :for="`ch-${key}`" class="capitalize">{{ key }}</Label>
          </div>
        </div>
        <div class="flex items-center gap-2 opacity-60">
          <Checkbox id="locked" disabled :model-value="true" />
          <Label for="locked">Disabled (checked)</Label>
        </div>
      </div>
    </DemoBlock>

    <DemoBlock title="Radio group">
      <RadioGroup v-model="plan" class="grid w-full max-w-md gap-2 sm:grid-cols-3" aria-label="Plan">
        <Label
          v-for="p in ['starter', 'pro', 'enterprise']"
          :key="p"
          :for="`plan-${p}`"
          class="has-[[data-state=checked]]:border-primary has-[[data-state=checked]]:bg-primary/5 flex cursor-pointer items-center gap-2 rounded-lg border p-3 capitalize"
        >
          <RadioGroupItem :id="`plan-${p}`" :value="p" />
          {{ p }}
        </Label>
      </RadioGroup>
    </DemoBlock>

    <DemoBlock title="Switch">
      <div class="w-full max-w-sm space-y-3">
        <div class="flex items-center justify-between rounded-lg border p-3">
          <div><Label for="airplane">Airplane mode</Label><p class="text-muted-foreground text-xs">Disables Wi-Fi</p></div>
          <Switch id="airplane" v-model="airplane" @update:model-value="(v: boolean) => v && (wifi = false)" />
        </div>
        <div class="flex items-center justify-between rounded-lg border p-3">
          <Label for="wifi">Wi-Fi</Label>
          <Switch id="wifi" v-model="wifi" :disabled="airplane" />
        </div>
      </div>
    </DemoBlock>

    <DemoBlock title="Slider" description="Single value and range.">
      <div class="w-full max-w-sm space-y-6">
        <div class="space-y-2">
          <div class="flex justify-between text-sm"><Label>Volume</Label><span class="tabular-nums">{{ volume[0] }}%</span></div>
          <Slider v-model="volume" :max="100" :step="1" aria-label="Volume" />
        </div>
        <div class="space-y-2">
          <div class="flex justify-between text-sm"><Label>Price range</Label><span class="tabular-nums">${{ price[0] }} – ${{ price[1] }}</span></div>
          <Slider v-model="price" :max="100" :step="5" :min-steps-between-thumbs="1" aria-label="Price range" />
        </div>
      </div>
    </DemoBlock>

    <DemoBlock title="File upload" description="Drag and drop or browse; images and PDFs up to 5 MB. Files stay in memory.">
      <div class="w-full max-w-lg">
        <FileDropzone v-model="files" accept="image/*,.pdf" :max-size-mb="5" :max-files="5" @rejected="(r) => toast.error('Some files were rejected', { description: r.join('\n') })" />
      </div>
    </DemoBlock>

    <DemoBlock title="Form validation" description="VeeValidate + Zod schema with live errors.">
      <form class="w-full max-w-md space-y-4" novalidate @submit="onSubmit">
        <Field :data-invalid="!!errors.username || undefined">
          <FieldLabel for="v-username">Username</FieldLabel>
          <Input id="v-username" v-model="username" v-bind="usernameAttrs" autocomplete="username" :aria-invalid="!!errors.username" />
          <FieldError v-if="errors.username">{{ errors.username }}</FieldError>
          <FieldDescription v-else>Lowercase letters, numbers and underscores.</FieldDescription>
        </Field>
        <Field :data-invalid="!!errors.email || undefined">
          <FieldLabel for="v-email">Email</FieldLabel>
          <Input id="v-email" v-model="email" v-bind="emailAttrs" type="email" :aria-invalid="!!errors.email" />
          <FieldError v-if="errors.email">{{ errors.email }}</FieldError>
        </Field>
        <Field :data-invalid="!!errors.age || undefined">
          <FieldLabel for="v-age">Age</FieldLabel>
          <Input id="v-age" v-model="age" v-bind="ageAttrs" inputmode="numeric" :aria-invalid="!!errors.age" />
          <FieldError v-if="errors.age">{{ errors.age }}</FieldError>
        </Field>
        <div class="flex gap-2">
          <Button type="submit" :disabled="isSubmitting">{{ isSubmitting ? 'Validating…' : 'Submit' }}</Button>
          <Button type="button" variant="outline" :disabled="!meta.dirty" @click="resetForm()">Reset</Button>
        </div>
      </form>
    </DemoBlock>

    <DemoBlock title="Multi-step form">
      <div class="w-full space-y-6">
        <Stepper v-model="step" class="flex w-full items-start gap-2">
          <StepperItem v-for="s in steps" :key="s.step" v-slot="{ state }" :step="s.step" class="relative flex w-full flex-col items-center justify-center" :disabled="s.step > step && !stepValid">
            <StepperSeparator v-if="s.step !== steps.length" class="bg-muted group-data-[state=completed]:bg-primary absolute top-5 right-[calc(-50%+20px)] left-[calc(50%+30px)] block h-0.5 shrink-0 rounded-full" />
            <StepperTrigger as-child>
              <Button :variant="state === 'completed' || state === 'active' ? 'default' : 'outline'" size="icon" :aria-label="`Step ${s.step}: ${s.title}${state === 'completed' ? ' (completed)' : ''}`" class="z-10 shrink-0 rounded-full" :class="state === 'active' && 'ring-ring ring-offset-background ring-2 ring-offset-2'">
                <CheckIcon v-if="state === 'completed'" class="size-5" />
                <StepperIndicator v-else class="bg-transparent">{{ s.step }}</StepperIndicator>
              </Button>
            </StepperTrigger>
            <div class="mt-2 flex flex-col items-center text-center">
              <StepperTitle class="text-sm font-semibold">{{ s.title }}</StepperTitle>
              <StepperDescription class="text-muted-foreground hidden text-xs sm:block">{{ s.description }}</StepperDescription>
            </div>
          </StepperItem>
        </Stepper>
        <div class="mx-auto max-w-sm space-y-3">
          <div v-if="step === 1" class="space-y-1.5">
            <Label for="wiz-name">Full name</Label>
            <Input id="wiz-name" v-model="wizard.name" placeholder="At least 2 characters" />
          </div>
          <RadioGroup v-else-if="step === 2" v-model="wizard.plan" aria-label="Plan">
            <div v-for="p in ['starter', 'pro', 'team']" :key="p" class="flex items-center gap-2">
              <RadioGroupItem :id="`wiz-${p}`" :value="p" /><Label :for="`wiz-${p}`" class="capitalize">{{ p }}</Label>
            </div>
          </RadioGroup>
          <div v-else class="bg-muted/50 rounded-lg p-3 text-sm">
            <p><span class="text-muted-foreground">Name:</span> {{ wizard.name }}</p>
            <p><span class="text-muted-foreground">Plan:</span> <span class="capitalize">{{ wizard.plan }}</span></p>
          </div>
          <div class="flex justify-between">
            <Button variant="outline" :disabled="step === 1" @click="step--">Back</Button>
            <Button v-if="step < 3" :disabled="!stepValid" @click="step++">Next</Button>
            <Button v-else @click="toast.success(`Welcome, ${wizard.name}!`); step = 1; wizard = { name: '', plan: 'pro' }">Finish</Button>
          </div>
        </div>
      </div>
    </DemoBlock>
  </div>
</template>
