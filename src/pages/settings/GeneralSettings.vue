<script setup lang="ts">
import { onMounted } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Spinner } from '@/components/ui/spinner'
import { Switch } from '@/components/ui/switch'
import { START_PAGES, type MotionPreference } from '@/config/settings'
import { useConfirm } from '@/composables/useConfirm'
import { useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

const store = useSettingsStore()
const ledger = useLedgerStore()
const confirm = useConfirm()

onMounted(() => ledger.load())

async function resetSettings() {
  if (!(await confirm({ title: 'Reset settings?', description: 'General settings return to their defaults.', confirmLabel: 'Reset' }))) return
  store.reset()
  toast.success('Settings reset')
}
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="text-base">Startup</CardTitle>
        <CardDescription>Choose the page shown when the app opens.</CardDescription>
      </CardHeader>
      <CardContent>
        <div class="flex items-center justify-between gap-4">
          <Label for="start-page">Start page</Label>
          <Select v-model="store.settings.startPage">
            <SelectTrigger id="start-page" class="w-48"><SelectValue /></SelectTrigger>
            <SelectContent><SelectItem v-for="p in START_PAGES" :key="p.path" :value="p.path">{{ p.label }}</SelectItem></SelectContent>
          </Select>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Transactions</CardTitle>
        <CardDescription>Choose the account a new transaction starts on.</CardDescription>
      </CardHeader>
      <CardContent>
        <div v-if="ledger.error && !ledger.loaded" class="flex flex-wrap items-center justify-between gap-2" role="alert">
          <p class="text-destructive text-sm">The accounts could not be loaded: {{ ledger.error }}</p>
          <Button variant="outline" size="sm" @click="ledger.load(true)">Try again</Button>
        </div>
        <p v-else-if="!ledger.loaded" class="text-muted-foreground flex items-center gap-2 text-sm" role="status"><Spinner class="size-4" /> Loading accounts…</p>
        <p v-else-if="!ledger.openAccounts.length" class="text-muted-foreground text-sm">Add an account first, then choose it here.</p>
        <div v-else class="space-y-2">
          <Label for="default-account">Default account</Label>
          <div class="max-w-sm">
            <NativeSelect
              id="default-account"
              class="w-full"
              :model-value="ledger.chosenAccountId"
              @update:model-value="(v) => (store.settings.defaultAccountId = String(v ?? ''))"
            >
              <NativeSelectOption value="">First account in the list</NativeSelectOption>
              <NativeSelectOption v-for="a in ledger.openAccounts" :key="a.id" :value="a.id">{{ a.name }}</NativeSelectOption>
            </NativeSelect>
          </div>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Behaviour</CardTitle>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="confirm-deletes">Confirm before deleting</Label>
            <p class="text-muted-foreground text-sm">Ask before removing transactions, accounts and other records.</p>
          </div>
          <Switch id="confirm-deletes" v-model="store.settings.confirmDeletes" />
        </div>
        <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
          <div class="min-w-0 flex-1 basis-28">
            <Label for="motion">Motion</Label>
            <p class="text-muted-foreground text-sm">Reduce animations and transitions.</p>
          </div>
          <Select :model-value="store.settings.motion" @update:model-value="(v) => (store.settings.motion = v as MotionPreference)">
            <SelectTrigger id="motion" class="w-36 sm:w-40"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="system">Follow system</SelectItem>
              <SelectItem value="reduce">Reduce</SelectItem>
              <SelectItem value="full">Full</SelectItem>
            </SelectContent>
          </Select>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Reset</CardTitle>
        <CardDescription>Data is stored only on this device.</CardDescription>
      </CardHeader>
      <CardContent class="flex flex-wrap gap-2">
        <Button variant="outline" @click="resetSettings">Reset settings</Button>
      </CardContent>
    </Card>
  </div>
</template>
