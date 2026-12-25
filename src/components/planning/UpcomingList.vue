<script setup lang="ts">
import { CalendarCheckIcon, RepeatIcon } from '@lucide/vue'
import { onMounted, ref, watch } from 'vue'
import { toast } from 'vue-sonner'
import PostOccurrenceDialog from '@/components/planning/PostOccurrenceDialog.vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Spinner } from '@/components/ui/spinner'
import { useConfirm } from '@/composables/useConfirm'
import { daysBetween } from '@/lib/recurrence'
import { dayLabel, todayIso } from '@/lib/register'
import { errorMessage } from '@/services/db'
import { ledgerBackend, type Occurrence } from '@/services/ledger'
import { formatMoney, useLedgerStore } from '@/stores/ledger'
import { useSettingsStore } from '@/stores/settings'

/** Overdue and upcoming scheduled items, with Post now and Skip. */
const props = withDefaults(defineProps<{ days?: number; limit?: number }>(), { days: 30, limit: 0 })
const emit = defineEmits<{ loaded: [items: Occurrence[]] }>()

const api = ledgerBackend()
const ledger = useLedgerStore()
const settings = useSettingsStore()
const confirm = useConfirm()

const today = ref(todayIso())
const items = ref<Occurrence[]>([])
const loading = ref(true)
const error = ref<string | null>(null)

async function load() {
  today.value = todayIso()
  error.value = null
  try {
    const all = await api.scheduleUpcoming(today.value, props.days)
    items.value = props.limit ? all.slice(0, props.limit) : all
    emit('loaded', all)
  } catch (e) {
    error.value = errorMessage(e)
  } finally {
    loading.value = false
  }
}

onMounted(load)
watch(() => ledger.revision, load)

const posting = ref<Occurrence | null>(null)
const postOpen = ref(false)

function post(o: Occurrence) {
  posting.value = o
  postOpen.value = true
}

async function skip(o: Occurrence) {
  const ok = await confirm({
    title: `Skip “${o.name}” on ${dayLabel(o.dueDate, today.value, settings.locale)}?`,
    description: 'Nothing is posted for this date; the schedule moves to its next date.',
    confirmLabel: 'Skip',
  })
  if (!ok) return
  try {
    await api.scheduleSkip(o.scheduleId, o.date)
    await ledger.changed()
  } catch (e) {
    toast.error('Not skipped', { description: errorMessage(e) })
  }
}

function money(o: Occurrence) {
  const c = ledger.accountCurrency(o.accountId)
  return formatMoney(o.amount, c, ledger.decimals(c), { sign: 'always' })
}

function when(o: Occurrence) {
  const d = daysBetween(today.value, o.dueDate)
  if (d < 0) return `${-d} day${d === -1 ? '' : 's'} overdue`
  if (d === 0) return 'Due today'
  return dayLabel(o.dueDate, today.value, settings.locale)
}

defineExpose({ load })
</script>

<template>
  <div>
    <div v-if="loading" class="text-muted-foreground flex items-center gap-2 text-sm" role="status"><Spinner class="size-4" /> Loading…</div>
    <p v-else-if="error" class="text-destructive text-sm" role="alert">{{ error }}</p>
    <div v-else-if="!items.length" class="text-muted-foreground flex items-center gap-2 py-4 text-sm">
      <CalendarCheckIcon class="size-4" aria-hidden="true" /> Nothing due in the next {{ days }} days.
    </div>
    <ul v-else class="divide-y">
      <li v-for="o in items" :key="`${o.scheduleId}:${o.date}`" class="flex flex-wrap items-center gap-x-3 gap-y-1 py-2">
        <div class="min-w-0 flex-1 basis-40">
          <p class="flex items-center gap-2 text-sm font-medium">
            <span class="truncate">{{ o.name }}</span>
            <RepeatIcon v-if="o.autoPost" class="text-muted-foreground size-3.5 shrink-0" aria-label="Posts automatically" />
          </p>
          <p class="text-xs" :class="o.overdue ? 'text-destructive font-medium' : 'text-muted-foreground'">
            {{ when(o) }}<template v-if="o.dueDate !== o.date"> (moved off a weekend)</template>
          </p>
        </div>
        <span class="text-sm tabular-nums" :class="o.amount > 0 ? 'text-emerald-700 dark:text-emerald-400' : ''">{{ money(o) }}</span>
        <Badge v-if="o.overdue" variant="destructive">Overdue</Badge>
        <div class="flex gap-1">
          <Button size="sm" variant="outline" :aria-label="`Post ${o.name} now`" @click="post(o)">Post</Button>
          <Button size="sm" variant="ghost" :aria-label="`Skip ${o.name}`" @click="skip(o)">Skip</Button>
        </div>
      </li>
    </ul>
    <PostOccurrenceDialog v-model:open="postOpen" :item="posting" />
  </div>
</template>
