<script setup lang="ts">
import { BellIcon, CalendarClockIcon, InfoIcon, PencilIcon, PlusIcon, RepeatIcon, Trash2Icon } from '@lucide/vue'
import { computed, onMounted, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import { toast } from 'vue-sonner'
import ScheduleEditor from '@/components/planning/ScheduleEditor.vue'
import UpcomingList from '@/components/planning/UpcomingList.vue'
import LoadErrorState from '@/components/shared/LoadErrorState.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { autoPosted } from '@/composables/useScheduleDuties'
import { describeFrequency, dueDate } from '@/lib/recurrence'
import { dayLabel, todayIso } from '@/lib/register'
import { alertPermission, requestAlertPermission } from '@/services/alerts'
import { errorMessage } from '@/services/db'
import { ledgerBackend, PREVIEW_NOTICE, type Schedule } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

const api = ledgerBackend()
const ledger = useLedgerStore()
const settings = useSettingsStore()
const confirm = useConfirm()
const preview = api.kind === 'preview'
const today = todayIso()

const schedules = ref<Schedule[]>([])
const loaded = ref(false)
const loadError = ref<string | null>(null)

async function load() {
  loadError.value = null
  try {
    await ledger.load()
    schedules.value = await api.scheduleList()
    loaded.value = true
  } catch (e) {
    loadError.value = errorMessage(e)
  }
}

onMounted(load)
watch(() => ledger.revision, load)

const sorted = computed(() =>
  [...schedules.value].sort((a, b) => Number(b.active) - Number(a.active) || (a.nextDate ?? '9999').localeCompare(b.nextDate ?? '9999') || a.name.localeCompare(b.name)),
)

const editorOpen = ref(false)
const editing = ref<Schedule | null>(null)

function edit(s: Schedule | null) {
  editing.value = s
  editorOpen.value = true
}

/** Ask for the notification permission once, when the first schedule is saved (not at first run). */
async function saved() {
  await ledger.changed()
  const wanted = settings.settings.alerts.billDue || settings.settings.alerts.overdue
  if (!wanted || (await alertPermission()) !== 'prompt') return
  toast('Get an alert before bills are due?', {
    description: 'Cuneva can remind you on this device. The alerts do not show names or amounts unless you choose that in Settings.',
    action: { label: 'Turn on', onClick: () => void requestAlertPermission() },
    duration: 15_000,
  })
}

async function remove(s: Schedule) {
  const ok = await confirm({
    title: `Delete schedule “${s.name}”?`,
    description: 'Transactions it already posted are kept.',
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (!ok) return
  try {
    await api.scheduleDelete(s.id)
    await ledger.changed()
  } catch (e) {
    toast.error('Not deleted', { description: errorMessage(e) })
  }
}

function money(s: Schedule) {
  const c = ledger.accountCurrency(s.accountId)
  return formatMoney(s.amount, c, ledger.decimals(c), { sign: 'always' })
}

function next(s: Schedule) {
  if (!s.nextDate) return 'Finished'
  return `Next ${dayLabel(dueDate(s.nextDate, s.frequency.weekend), today, settings.locale)}`
}
</script>

<template>
  <div class="mx-auto w-full max-w-4xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Schedules" description="Bills, income and transfers that repeat." :icon="CalendarClockIcon">
      <template #actions>
        <Button :disabled="!ledger.openAccounts.length" @click="edit(null)"><PlusIcon aria-hidden="true" /> Add schedule</Button>
      </template>
    </PageHeader>

    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>

    <Alert v-if="autoPosted.length">
      <RepeatIcon aria-hidden="true" />
      <AlertDescription>
        Posted automatically since Cuneva opened: {{ autoPosted.map((p) => `${p.name} (${dayLabel(p.date, today, settings.locale)})`).join(', ') }}.
        They are marked as cleared; edit or delete them in <RouterLink to="/transactions" class="underline underline-offset-4">Transactions</RouterLink>.
      </AlertDescription>
    </Alert>

    <LoadErrorState v-if="loadError" title="Schedules could not be loaded" :message="loadError" @retry="load" />
    <div v-else-if="!loaded" class="text-muted-foreground flex items-center gap-2 text-sm" role="status"><Spinner class="size-4" /> Loading schedules…</div>
    <div v-else-if="!schedules.length" class="flex flex-col items-center gap-3 rounded-lg border border-dashed px-4 py-12 text-center">
      <CalendarClockIcon class="text-muted-foreground size-8" aria-hidden="true" />
      <p class="font-medium">No schedules yet</p>
      <p class="text-muted-foreground max-w-sm text-sm">Add rent, a salary, an EMI or a SIP once. Cuneva lists it when it is due and can post it for you.</p>
      <p v-if="!ledger.openAccounts.length" class="text-muted-foreground text-sm">
        First <RouterLink to="/accounts" class="underline underline-offset-4">add an account</RouterLink>.
      </p>
      <Button v-else variant="outline" @click="edit(null)"><PlusIcon aria-hidden="true" /> Add schedule</Button>
    </div>
    <template v-else>
      <Card>
        <CardHeader>
          <CardTitle class="text-base">Due in the next 30 days</CardTitle>
          <CardDescription>Post checks the amount and date first. Skip moves a schedule to its next date.</CardDescription>
        </CardHeader>
        <CardContent><UpcomingList :days="30" /></CardContent>
      </Card>

      <section aria-labelledby="all-schedules" class="space-y-3">
        <div class="flex items-center justify-between gap-2">
          <h2 id="all-schedules" class="text-sm font-medium">All schedules</h2>
          <RouterLink to="/settings/notifications" class="text-muted-foreground flex items-center gap-1 text-xs underline-offset-4 hover:underline">
            <BellIcon class="size-3.5" aria-hidden="true" /> Alerts
          </RouterLink>
        </div>
        <ul class="divide-y rounded-lg border">
          <li v-for="s in sorted" :key="s.id" class="flex flex-wrap items-center gap-x-3 gap-y-1 px-3 py-3" :class="{ 'opacity-60': !s.active }">
            <div class="min-w-0 flex-1 basis-48">
              <p class="flex flex-wrap items-center gap-2 text-sm font-medium">
                {{ s.name }}
                <Badge v-if="!s.active" variant="outline">Paused</Badge>
                <Badge v-if="s.autoPost" variant="secondary">Auto-post</Badge>
              </p>
              <p class="text-muted-foreground text-xs">{{ describeFrequency(s.frequency, s.startDate) }} · {{ next(s) }}</p>
            </div>
            <span class="text-sm tabular-nums">{{ money(s) }}</span>
            <div class="flex">
              <Button variant="ghost" size="icon" :aria-label="`Edit ${s.name}`" @click="edit(s)"><PencilIcon aria-hidden="true" /></Button>
              <Button variant="ghost" size="icon" :aria-label="`Delete ${s.name}`" @click="remove(s)"><Trash2Icon aria-hidden="true" /></Button>
            </div>
          </li>
        </ul>
      </section>
    </template>

    <ScheduleEditor v-model:open="editorOpen" :schedule="editing" @saved="saved" />
  </div>
</template>
