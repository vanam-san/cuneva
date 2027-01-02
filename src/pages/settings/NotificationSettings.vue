<script setup lang="ts">
import { AlertTriangleIcon, BellOffIcon, InfoIcon } from '@lucide/vue'
import { onMounted, ref } from 'vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { Switch } from '@/components/ui/switch'
import { BILL_DUE_DAYS } from '@/config/settings'
import { useConfirm } from '@/composables/useConfirm'
import { isTauri } from '@/composables/usePlatform'
import { alertPermission, alertsAvailable, blockedChannels, CHANNEL_BILLS, CHANNEL_BUDGET, CHANNEL_OVERDUE, requestAlertPermission, type AlertPermission } from '@/services/alerts'
import { useSettingsStore } from '@/stores/settings'

/**
 * Local alerts for scheduled items. The permission is asked for here, when an alert is switched
 * on, never at first run. Details (names and amounts) stay off unless chosen, with a warning.
 */
const store = useSettingsStore()
const confirm = useConfirm()
const onComputer = isTauri() && !alertsAvailable()
const permission = ref<AlertPermission>('unavailable')
const blocked = ref<string[]>([])

async function refresh() {
  permission.value = await alertPermission()
  blocked.value = await blockedChannels()
}

onMounted(refresh)

async function ask() {
  permission.value = await requestAlertPermission()
}

/** Switching an alert on is the moment to ask for the permission. */
async function setAlert(key: 'billDue' | 'overdue' | 'budget', on: boolean) {
  store.settings.alerts[key] = on
  if (on && permission.value === 'prompt') await ask()
}

async function setDetails(on: boolean) {
  if (on) {
    const ok = await confirm({
      title: 'Show names and amounts in alerts?',
      description:
        'Alerts can appear on the lock screen, on a watch and in apps that read notifications. Anyone who sees them would see who you pay and how much.',
      confirmLabel: 'Show details',
    })
    if (!ok) return
  }
  store.settings.alerts.showDetails = on
}

const dayLabel = (n: number) => (n === 0 ? 'On the day' : n === 1 ? '1 day before' : `${n} days before`)
</script>

<template>
  <div class="space-y-6">
    <Alert v-if="permission === 'unavailable'">
      <InfoIcon aria-hidden="true" />
      <AlertDescription v-if="onComputer">
        Alerts work in the Android app only. On this computer, Cuneva shows overdue items in a banner when you open it. These settings are saved
        and go with your backup.
      </AlertDescription>
      <AlertDescription v-else>Alerts work in the Android app. In this browser preview the settings are saved but no alert is shown.</AlertDescription>
    </Alert>
    <Alert v-else-if="permission === 'denied'" variant="destructive">
      <BellOffIcon aria-hidden="true" />
      <AlertDescription>
        Notifications are off for Cuneva. Turn them on in Android's settings: Apps › Cuneva › Notifications. The overdue banner in the app still shows.
      </AlertDescription>
    </Alert>
    <Alert v-else-if="permission === 'prompt' && (store.settings.alerts.billDue || store.settings.alerts.overdue || store.settings.alerts.budget)">
      <BellOffIcon aria-hidden="true" />
      <AlertDescription class="flex flex-wrap items-center gap-3">
        Cuneva may not show notifications yet.
        <Button size="sm" variant="outline" @click="ask">Allow notifications</Button>
      </AlertDescription>
    </Alert>
    <Alert v-if="blocked.length">
      <AlertTriangleIcon aria-hidden="true" />
      <AlertDescription>
        {{ [blocked.includes(CHANNEL_BILLS) && '“Bills due”', blocked.includes(CHANNEL_OVERDUE) && '“Overdue”', blocked.includes(CHANNEL_BUDGET) && '“Budget”'].filter(Boolean).join(' and ') }}
        alerts are switched off in Android's settings for Cuneva.
      </AlertDescription>
    </Alert>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Schedule alerts</CardTitle>
        <CardDescription>
          Shown from 09:00 on an Android phone or tablet, also when Cuneva is closed; Android may hold one back for up to an hour to save battery. After the phone restarts, open Cuneva once to set them again. Nothing is sent anywhere.
        </CardDescription>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="alert-bill">Bill due</Label>
            <p class="text-muted-foreground text-sm">Before a scheduled bill or transfer goes out.</p>
          </div>
          <Switch id="alert-bill" :model-value="store.settings.alerts.billDue" @update:model-value="(v) => setAlert('billDue', v)" />
        </div>
        <div class="flex items-center justify-between gap-4">
          <Label for="alert-days">When</Label>
          <NativeSelect id="alert-days" v-model.number="store.settings.alerts.billDueDays" class="w-44" :disabled="!store.settings.alerts.billDue">
            <NativeSelectOption v-for="n in BILL_DUE_DAYS" :key="n" :value="n">{{ dayLabel(n) }}</NativeSelectOption>
          </NativeSelect>
        </div>
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="alert-overdue">Overdue</Label>
            <p class="text-muted-foreground text-sm">The day after a bill's due date, if it was not posted or skipped. Not for auto-post schedules.</p>
          </div>
          <Switch id="alert-overdue" :model-value="store.settings.alerts.overdue" @update:model-value="(v) => setAlert('overdue', v)" />
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Budget alerts</CardTitle>
        <CardDescription>Checked when you open Cuneva and after each change, so they arrive while you use the app.</CardDescription>
      </CardHeader>
      <CardContent>
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="alert-budget">Category nearly spent</Label>
            <p class="text-muted-foreground text-sm">Once when a category reaches 80% of its money for the month, and once at 100%.</p>
          </div>
          <Switch id="alert-budget" :model-value="store.settings.alerts.budget" @update:model-value="(v) => setAlert('budget', v)" />
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Privacy</CardTitle>
      </CardHeader>
      <CardContent>
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="alert-details">Show details</Label>
            <p class="text-muted-foreground text-sm">Off: alerts name no payee, category or amount, such as “A bill is due in 3 days”.</p>
          </div>
          <Switch id="alert-details" :model-value="store.settings.alerts.showDetails" @update:model-value="setDetails" />
        </div>
      </CardContent>
    </Card>
  </div>
</template>
