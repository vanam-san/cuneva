<script setup lang="ts">
import { ArrowRightIcon, LayoutDashboardIcon } from '@lucide/vue'
import { onMounted } from 'vue'
import { RouterLink } from 'vue-router'
import UpcomingList from '@/components/planning/UpcomingList.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { useLedgerStore } from '@/stores/ledger'

/** Phase 6 brings the "Upcoming" card; budget, balances and recent activity follow in Phase 7. */
const ledger = useLedgerStore()
onMounted(() => void ledger.load())
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Dashboard" description="This month at a glance: spending against budget, balances and what is coming up." :icon="LayoutDashboardIcon" />

    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-2">
        <div class="space-y-1.5">
          <CardTitle class="text-base">Upcoming</CardTitle>
          <CardDescription>Scheduled items due in the next 14 days.</CardDescription>
        </div>
        <RouterLink to="/schedules" class="text-muted-foreground flex items-center gap-1 text-sm underline-offset-4 hover:underline">
          Schedules <ArrowRightIcon class="size-4" aria-hidden="true" />
        </RouterLink>
      </CardHeader>
      <CardContent><UpcomingList :days="14" :limit="6" /></CardContent>
    </Card>

    <PhaseNotice :phase="7" feature="Spending against budget, balances, net worth and recent transactions" />
  </div>
</template>
