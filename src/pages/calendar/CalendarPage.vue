<script setup lang="ts">
import type { CalendarOptions, DateSelectArg, EventClickArg, EventDropArg } from '@fullcalendar/core'
import type { EventResizeDoneArg } from '@fullcalendar/interaction'
import dayGridPlugin from '@fullcalendar/daygrid'
import interactionPlugin from '@fullcalendar/interaction'
import listPlugin from '@fullcalendar/list'
import timeGridPlugin from '@fullcalendar/timegrid'
import FullCalendar from '@fullcalendar/vue3'
import { CalendarDaysIcon, PlusIcon } from '@lucide/vue'
import { useMediaQuery } from '@vueuse/core'
import { computed, reactive, ref } from 'vue'
import { toast } from 'vue-sonner'
import SearchInput from '@/components/forms/SearchInput.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import { useConfirm } from '@/composables/useConfirm'
import { usePersistentState } from '@/composables/usePersistentState'
import {
  EVENT_CATEGORIES,
  type CalendarEvent,
  type EventCategory,
  demoEvents,
  filterEvents,
  isCalendarEventList,
  isoDate,
  newEventId,
  removeEvent,
  upsertEvent,
} from '@/data/calendar'
import { useSettingsStore } from '@/stores/settings'

const settings = useSettingsStore()
const confirm = useConfirm()
const isMobile = useMediaQuery('(max-width: 767px)')

const { state: events, reset } = usePersistentState<CalendarEvent[]>('calendar', {
  version: 1,
  defaults: () => demoEvents(),
  validate: (raw) => (isCalendarEventList(raw) ? raw : null),
})

const activeCategories = ref<EventCategory[]>(EVENT_CATEGORIES.map((c) => c.id))
const query = ref('')
const visible = computed(() => filterEvents(events.value, activeCategories.value, query.value))
const colorOf = (c: EventCategory) => EVENT_CATEGORIES.find((x) => x.id === c)!.color

function toggleCategory(id: EventCategory, on: boolean) {
  activeCategories.value = on ? [...activeCategories.value, id] : activeCategories.value.filter((c) => c !== id)
}

// Editor dialog
const dialogOpen = ref(false)
const draft = reactive<CalendarEvent & { date: string; startTime: string; endTime: string; endDate: string }>({
  id: '',
  title: '',
  start: '',
  end: '',
  allDay: false,
  category: 'work',
  notes: '',
  date: '',
  endDate: '',
  startTime: '09:00',
  endTime: '10:00',
})
const isNew = computed(() => !events.value.some((e) => e.id === draft.id))
const draftError = computed(() => {
  if (!draft.title.trim()) return 'Enter a title'
  if (!draft.date) return 'Choose a date'
  if (draft.allDay ? (draft.endDate || draft.date) < draft.date : draft.endTime <= draft.startTime) return 'End must be after start'
  return ''
})

function openEditor(event: Partial<CalendarEvent> & { start: string }) {
  const start = event.start
  const date = start.slice(0, 10)
  Object.assign(draft, {
    id: event.id ?? newEventId(),
    title: event.title ?? '',
    allDay: event.allDay ?? false,
    category: event.category ?? 'work',
    notes: event.notes ?? '',
    date,
    endDate: event.allDay && event.end ? addDays(event.end, -1) : date,
    startTime: start.length > 10 ? start.slice(11, 16) : '09:00',
    endTime: event.end && event.end.length > 10 ? event.end.slice(11, 16) : '10:00',
  })
  dialogOpen.value = true
}

function addDays(date: string, n: number) {
  const d = new Date(`${date}T00:00:00`)
  d.setDate(d.getDate() + n)
  return isoDate(d)
}

function save() {
  if (draftError.value) return
  const event: CalendarEvent = {
    id: draft.id,
    title: draft.title.trim(),
    category: draft.category,
    notes: draft.notes?.trim() || undefined,
    allDay: draft.allDay,
    start: draft.allDay ? draft.date : `${draft.date}T${draft.startTime}:00`,
    // FullCalendar treats all-day end dates as exclusive.
    end: draft.allDay ? addDays(draft.endDate || draft.date, 1) : `${draft.date}T${draft.endTime}:00`,
  }
  const created = isNew.value
  events.value = upsertEvent(events.value, event)
  dialogOpen.value = false
  toast.success(created ? 'Event created' : 'Event updated')
}

async function remove() {
  const ok = await confirm({ title: `Delete “${draft.title}”?`, confirmLabel: 'Delete', destructive: true, respectSkipSetting: true })
  if (!ok) return
  const removed = events.value.find((e) => e.id === draft.id)
  events.value = removeEvent(events.value, draft.id)
  dialogOpen.value = false
  toast.success('Event deleted', { action: removed ? { label: 'Undo', onClick: () => (events.value = upsertEvent(events.value, removed)) } : undefined })
}

function toStored(start: Date | null, end: Date | null, allDay: boolean) {
  const s = start ?? new Date()
  const e = end ?? new Date(s.getTime() + 60 * 60_000)
  const local = (d: Date) => `${isoDate(d)}T${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}:00`
  return allDay ? { start: isoDate(s), end: isoDate(end ?? new Date(s.getTime() + 86_400_000)) } : { start: local(s), end: local(e) }
}

function onMove(arg: EventDropArg | EventResizeDoneArg) {
  const existing = events.value.find((e) => e.id === arg.event.id)
  if (!existing) return
  events.value = upsertEvent(events.value, { ...existing, allDay: arg.event.allDay, ...toStored(arg.event.start, arg.event.end, arg.event.allDay) })
}

const options = computed<CalendarOptions>(() => ({
  plugins: [dayGridPlugin, timeGridPlugin, listPlugin, interactionPlugin],
  initialView: isMobile.value ? 'listWeek' : 'dayGridMonth',
  headerToolbar: isMobile.value
    ? { left: 'prev,next', center: 'title', right: 'today' }
    : { left: 'prev,next today', center: 'title', right: 'dayGridMonth,timeGridWeek,timeGridDay,listWeek' },
  footerToolbar: isMobile.value ? { center: 'dayGridMonth,timeGridDay,listWeek' } : undefined,
  buttonText: { today: 'Today', month: 'Month', week: 'Week', day: 'Day', list: 'Agenda' },
  locale: settings.locale,
  firstDay: settings.settings.weekStartsOn,
  eventTimeFormat: { hour: 'numeric', minute: '2-digit', hour12: settings.settings.timeFormat === '12h' },
  height: 'auto',
  nowIndicator: true,
  editable: true,
  selectable: true,
  selectMirror: true,
  dayMaxEvents: 3,
  // Tinted background with body text (not white on the category colour) keeps event titles at
  // 4.5:1 or better in both themes; the solid colour stays on the border and the list dot.
  events: visible.value.map((e) => ({ ...e, backgroundColor: `color-mix(in oklch, ${colorOf(e.category)} 22%, var(--card))`, borderColor: colorOf(e.category), textColor: 'var(--foreground)' })),
  select: (arg: DateSelectArg) => {
    arg.view.calendar.unselect()
    openEditor({ ...toStored(arg.start, arg.end, arg.allDay), allDay: arg.allDay })
  },
  eventClick: (arg: EventClickArg) => {
    const e = events.value.find((x) => x.id === arg.event.id)
    if (e) openEditor(e)
  },
  eventDrop: onMove,
  eventResize: onMove,
}))

async function resetDemo() {
  if (await confirm({ title: 'Reset calendar?', description: 'Restores the original demo events.', confirmLabel: 'Reset' })) reset()
}
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-4 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Calendar" description="Click a day or drag across slots to add an event; drag events to move them." :icon="CalendarDaysIcon">
      <template #actions>
        <DemoBadge />
        <Button variant="outline" size="sm" @click="resetDemo">Reset</Button>
        <Button size="sm" @click="openEditor({ start: isoDate(new Date()) })"><PlusIcon /> New event</Button>
      </template>
    </PageHeader>

    <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
      <SearchInput v-model="query" class="w-full sm:w-56" placeholder="Search events…" aria-label="Search events" />
      <div v-for="c in EVENT_CATEGORIES" :key="c.id" class="flex items-center gap-2">
        <Checkbox :id="`cat-${c.id}`" :model-value="activeCategories.includes(c.id)" @update:model-value="(v) => toggleCategory(c.id, v === true)" />
        <Label :for="`cat-${c.id}`" class="flex items-center gap-1.5 font-normal">
          <span class="size-2.5 rounded-full" :style="{ background: c.color }" />{{ c.label }}
        </Label>
      </div>
      <span class="text-muted-foreground ml-auto text-xs">{{ visible.length }} of {{ events.length }} events</span>
    </div>

    <div class="uitemplate-calendar bg-card rounded-xl border p-2 sm:p-4">
      <FullCalendar :options="options" />
    </div>

    <Dialog v-model:open="dialogOpen">
      <DialogContent class="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{{ isNew ? 'New event' : 'Edit event' }}</DialogTitle>
          <DialogDescription>Events are stored on this device (demo data).</DialogDescription>
        </DialogHeader>
        <form class="space-y-4" @submit.prevent="save">
          <div class="space-y-1.5">
            <Label for="ev-title">Title</Label>
            <Input id="ev-title" v-model="draft.title" autofocus maxlength="80" />
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div class="space-y-1.5">
              <Label for="ev-date">{{ draft.allDay ? 'Start date' : 'Date' }}</Label>
              <Input id="ev-date" v-model="draft.date" type="date" />
            </div>
            <div class="space-y-1.5">
              <Label for="ev-cat">Category</Label>
              <Select v-model="draft.category">
                <SelectTrigger id="ev-cat" class="w-full"><SelectValue /></SelectTrigger>
                <SelectContent><SelectItem v-for="c in EVENT_CATEGORIES" :key="c.id" :value="c.id">{{ c.label }}</SelectItem></SelectContent>
              </Select>
            </div>
          </div>
          <div class="flex items-center justify-between"><Label for="ev-allday">All day</Label><Switch id="ev-allday" v-model="draft.allDay" /></div>
          <div v-if="draft.allDay" class="space-y-1.5">
            <Label for="ev-enddate">End date</Label>
            <Input id="ev-enddate" v-model="draft.endDate" type="date" :min="draft.date" />
          </div>
          <div v-else class="grid grid-cols-2 gap-3">
            <div class="space-y-1.5"><Label for="ev-start">Starts</Label><Input id="ev-start" v-model="draft.startTime" type="time" /></div>
            <div class="space-y-1.5"><Label for="ev-end">Ends</Label><Input id="ev-end" v-model="draft.endTime" type="time" /></div>
          </div>
          <div class="space-y-1.5">
            <Label for="ev-notes">Notes</Label>
            <Textarea id="ev-notes" v-model="draft.notes" maxlength="500" />
          </div>
          <p v-if="draftError" class="text-destructive text-sm" role="alert">{{ draftError }}</p>
          <DialogFooter class="gap-2 sm:justify-between">
            <Button v-if="!isNew" type="button" variant="destructive" @click="remove">Delete</Button>
            <span v-else />
            <div class="flex gap-2">
              <Button type="button" variant="outline" @click="dialogOpen = false">Cancel</Button>
              <Button type="submit" :disabled="!!draftError">Save</Button>
            </div>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  </div>
</template>

<style>
/* Map FullCalendar's theme variables onto the app's design tokens. */
.uitemplate-calendar {
  --fc-border-color: var(--border);
  --fc-page-bg-color: var(--card);
  --fc-neutral-bg-color: var(--muted);
  --fc-list-event-hover-bg-color: var(--accent);
  --fc-today-bg-color: color-mix(in oklch, var(--primary) 8%, transparent);
  --fc-now-indicator-color: var(--destructive);
  --fc-button-bg-color: var(--secondary);
  --fc-button-border-color: var(--border);
  --fc-button-text-color: var(--secondary-foreground);
  --fc-button-hover-bg-color: var(--accent);
  --fc-button-hover-border-color: var(--border);
  --fc-button-active-bg-color: var(--primary);
  --fc-button-active-border-color: var(--primary);
  --fc-highlight-color: color-mix(in oklch, var(--primary) 15%, transparent);
  font-size: 0.8125rem;
}
.uitemplate-calendar .fc .fc-button-primary:not(:disabled).fc-button-active { color: var(--primary-foreground); }
.uitemplate-calendar .fc .fc-button { font-size: 0.8125rem; text-transform: none; box-shadow: none; }
.uitemplate-calendar .fc .fc-toolbar-title { font-size: 1.05rem; font-weight: 600; }
.uitemplate-calendar .fc a { color: inherit; }
/* FullCalendar fades days of other months to 30 %, below 4.5:1; 70 % stays readable. */
.uitemplate-calendar .fc .fc-day-other .fc-daygrid-day-top { opacity: 0.7; }
.uitemplate-calendar .fc .fc-list-day-cushion { background: var(--muted); }
.uitemplate-calendar .fc-theme-standard .fc-popover { background: var(--popover); }
@media (max-width: 767px) {
  .uitemplate-calendar .fc .fc-toolbar { gap: 0.5rem; }
  .uitemplate-calendar .fc .fc-toolbar-title { font-size: 0.95rem; }
}
</style>
