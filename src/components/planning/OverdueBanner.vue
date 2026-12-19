<script setup lang="ts">
import { AlertCircleIcon } from '@lucide/vue'
import { ref, watch } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { todayIso } from '@/lib/register'
import { ledgerBackend } from '@/services/ledger'
import { useAccessStore } from '@/stores/access'
import { useLedgerStore } from '@/stores/ledger'

/**
 * A slim banner above every page while scheduled items are overdue (not on the Schedules page,
 * which lists them). Alerts can be switched off or blocked; this cannot be missed.
 */
const api = ledgerBackend()
const ledger = useLedgerStore()
const access = useAccessStore()
const route = useRoute()
const count = ref(0)

async function load() {
  if (access.status !== 'unlocked' && access.status !== 'inactive') {
    count.value = 0
    return
  }
  try {
    const items = await api.scheduleUpcoming(todayIso(), 0)
    count.value = items.filter((o) => o.overdue).length
  } catch {
    count.value = 0
  }
}

watch([() => ledger.revision, () => access.status, () => route.path], load, { immediate: true })
</script>

<template>
  <div
    v-if="count && route.path !== '/schedules'"
    class="bg-destructive/10 text-destructive flex items-center gap-2 border-b px-4 py-2 text-sm"
    role="status"
  >
    <AlertCircleIcon class="size-4 shrink-0" aria-hidden="true" />
    <span class="flex-1">{{ count }} scheduled item{{ count === 1 ? ' is' : 's are' }} overdue.</span>
    <RouterLink to="/schedules" class="font-medium underline underline-offset-4">Review</RouterLink>
  </div>
</template>
