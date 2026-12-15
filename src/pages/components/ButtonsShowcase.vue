<script setup lang="ts">
import { ArrowRightIcon, BoldIcon, CopyIcon, ItalicIcon, MailIcon, PlusIcon, SettingsIcon, Trash2Icon, UnderlineIcon } from '@lucide/vue'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import DemoBlock from '@/components/showcase/DemoBlock.vue'
import ShowcaseToc from '@/components/showcase/ShowcaseToc.vue'
import { Button, type ButtonVariants } from '@/components/ui/button'
import { ButtonGroup } from '@/components/ui/button-group'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'

const VARIANTS = ['default', 'secondary', 'destructive', 'outline', 'ghost', 'link'] as const
const SIZES = ['xs', 'sm', 'default', 'lg'] as const

const variant = ref<NonNullable<ButtonVariants['variant']>>('default')
const size = ref<NonNullable<ButtonVariants['size']>>('default')
const label = ref('Save changes')
const withIcon = ref(true)
const disabled = ref(false)
const loading = ref(false)

const code = computed(
  () => `<Button variant="${variant.value}" size="${size.value}"${disabled.value || loading.value ? ' disabled' : ''}>${label.value}</Button>`,
)

const busy = ref<string | null>(null)
function simulate(id: string) {
  busy.value = id
  setTimeout(() => {
    busy.value = null
    toast.success('Done', { description: `"${id}" finished after 1.5s (simulated).` })
  }, 1500)
}

const formatting = ref<string[]>(['bold'])
</script>

<template>
  <div class="space-y-6">
    <ShowcaseToc :items="['Playground', 'Variants', 'Sizes', 'Icon buttons', 'Loading', 'Disabled', 'Button groups']" />

    <DemoBlock title="Playground" description="Change properties and see the result live.">
      <div class="flex w-full flex-col items-center gap-4">
        <Button :variant="variant" :size="size" :disabled="disabled || loading" @click="toast(`${label} clicked`)">
          <Spinner v-if="loading" />
          <MailIcon v-else-if="withIcon" />
          {{ loading ? 'Please wait' : label }}
        </Button>
        <code class="bg-muted text-muted-foreground max-w-full overflow-x-auto rounded px-2 py-1 text-xs">{{ code }}</code>
      </div>
      <template #controls>
        <div class="space-y-1.5">
          <Label for="btn-variant">Variant</Label>
          <Select v-model="variant">
            <SelectTrigger id="btn-variant" class="w-full"><SelectValue /></SelectTrigger>
            <SelectContent><SelectItem v-for="v in VARIANTS" :key="v" :value="v">{{ v }}</SelectItem></SelectContent>
          </Select>
        </div>
        <div class="space-y-1.5">
          <Label for="btn-size">Size</Label>
          <Select v-model="size">
            <SelectTrigger id="btn-size" class="w-full"><SelectValue /></SelectTrigger>
            <SelectContent><SelectItem v-for="s in SIZES" :key="s" :value="s">{{ s }}</SelectItem></SelectContent>
          </Select>
        </div>
        <div class="space-y-1.5">
          <Label for="btn-label">Label</Label>
          <Input id="btn-label" v-model="label" maxlength="40" />
        </div>
        <div class="flex items-center justify-between"><Label for="btn-icon">Icon</Label><Switch id="btn-icon" v-model="withIcon" /></div>
        <div class="flex items-center justify-between"><Label for="btn-loading">Loading</Label><Switch id="btn-loading" v-model="loading" /></div>
        <div class="flex items-center justify-between"><Label for="btn-disabled">Disabled</Label><Switch id="btn-disabled" v-model="disabled" /></div>
      </template>
    </DemoBlock>

    <DemoBlock title="Variants" description="Primary (default), secondary, destructive, outline, ghost and link.">
      <Button v-for="v in VARIANTS" :key="v" :variant="v" class="capitalize" @click="toast(`${v} button clicked`)">
        {{ v === 'default' ? 'Primary' : v }}
      </Button>
    </DemoBlock>

    <DemoBlock title="Sizes">
      <Button v-for="s in SIZES" :key="s" :size="s">Size {{ s }}</Button>
    </DemoBlock>

    <DemoBlock title="Icon buttons" description="Icon-only buttons need an accessible label.">
      <Button size="icon-sm" variant="outline" aria-label="Add"><PlusIcon /></Button>
      <Button size="icon" variant="outline" aria-label="Settings"><SettingsIcon /></Button>
      <Button size="icon-lg" aria-label="Copy" @click="toast.success('Copied (demo)')"><CopyIcon /></Button>
      <Button size="icon" variant="destructive" aria-label="Delete"><Trash2Icon /></Button>
      <Button variant="secondary">Continue <ArrowRightIcon /></Button>
    </DemoBlock>

    <DemoBlock title="Loading" description="Click to run a simulated 1.5 s task.">
      <Button :disabled="busy === 'save'" @click="simulate('save')">
        <Spinner v-if="busy === 'save'" />{{ busy === 'save' ? 'Saving…' : 'Save' }}
      </Button>
      <Button variant="outline" :disabled="busy === 'sync'" @click="simulate('sync')">
        <Spinner v-if="busy === 'sync'" />{{ busy === 'sync' ? 'Syncing…' : 'Sync now' }}
      </Button>
    </DemoBlock>

    <DemoBlock title="Disabled">
      <Button v-for="v in VARIANTS" :key="v" :variant="v" disabled class="capitalize">{{ v }}</Button>
    </DemoBlock>

    <DemoBlock title="Button groups" description="Grouped actions and a toggle group.">
      <ButtonGroup>
        <Button variant="outline" @click="toast('Archive')">Archive</Button>
        <Button variant="outline" @click="toast('Report')">Report</Button>
        <Button variant="outline" @click="toast('Snooze')">Snooze</Button>
      </ButtonGroup>
      <ToggleGroup v-model="formatting" type="multiple" variant="outline" aria-label="Text formatting">
        <ToggleGroupItem value="bold" aria-label="Bold"><BoldIcon /></ToggleGroupItem>
        <ToggleGroupItem value="italic" aria-label="Italic"><ItalicIcon /></ToggleGroupItem>
        <ToggleGroupItem value="underline" aria-label="Underline"><UnderlineIcon /></ToggleGroupItem>
      </ToggleGroup>
      <span class="text-muted-foreground text-sm">Active: {{ formatting.join(', ') || 'none' }}</span>
    </DemoBlock>
  </div>
</template>
