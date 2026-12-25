<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon, Settings2Icon, Trash2Icon } from '@lucide/vue'
import { computed, defineAsyncComponent, ref } from 'vue'
import ItemDialog from '@/components/dashboard/ItemDialog.vue'
import BudgetPanel from '@/components/dashboard/panels/BudgetPanel.vue'
import FiguresPanel from '@/components/dashboard/panels/FiguresPanel.vue'
import RecentPanel from '@/components/dashboard/panels/RecentPanel.vue'
import UpcomingPanel from '@/components/dashboard/panels/UpcomingPanel.vue'
import { Button } from '@/components/ui/button'
import { provideDashboardData } from '@/composables/useDashboardData'
import type { ChartId } from '@/config/charts'
import { fillRows, isChart, kindInfo, type Dashboard, type DashboardItem, type PanelId } from '@/lib/dashboards'
import { useDashboardsStore } from '@/stores/dashboards'

/** The items of one dashboard: one column on a phone, two on a tablet. */
const props = defineProps<{ dashboard: Dashboard; editing: boolean }>()

// Charts load after the first screen, so ECharts never slows the dashboard down.
const DashboardChart = defineAsyncComponent(() => import('@/components/dashboard/DashboardChart.vue'))
const PANEL: Record<PanelId, unknown> = { figures: FiguresPanel, budget: BudgetPanel, upcoming: UpcomingPanel, recent: RecentPanel }

provideDashboardData()
const store = useDashboardsStore()

const items = computed(() => props.dashboard.items)
const fullWidth = computed(() => fillRows(items.value.map((i) => i.wide)))
const titleOf = (i: DashboardItem) => i.title || kindInfo(i.kind).title
const asChart = (i: DashboardItem) => i as DashboardItem & { kind: ChartId }

const configuring = ref<DashboardItem | null>(null)
const dialogOpen = ref(false)
function configure(item: DashboardItem) {
  configuring.value = item
  dialogOpen.value = true
}
</script>

<template>
  <ul class="grid grid-cols-1 gap-6 md:grid-cols-2" :aria-label="dashboard.name">
    <li v-for="(item, i) in items" :key="item.id" class="flex min-w-0 flex-col gap-2" :class="fullWidth[i] ? 'md:col-span-2' : ''" :data-item="item.kind">
      <div v-if="editing" class="bg-muted flex items-center gap-1 rounded-lg p-1 pl-3">
        <span class="min-w-0 flex-1 truncate text-sm font-medium">{{ titleOf(item) }}</span>
        <Button size="icon" variant="ghost" :disabled="i === 0" :aria-label="`Move ${titleOf(item)} up`" @click="store.moveItem(dashboard.id, item.id, -1)"><ArrowUpIcon /></Button>
        <Button size="icon" variant="ghost" :disabled="i === items.length - 1" :aria-label="`Move ${titleOf(item)} down`" @click="store.moveItem(dashboard.id, item.id, 1)"><ArrowDownIcon /></Button>
        <Button size="icon" variant="ghost" :aria-label="`Settings for ${titleOf(item)}`" @click="configure(item)"><Settings2Icon /></Button>
        <Button size="icon" variant="ghost" :aria-label="`Remove ${titleOf(item)}`" @click="store.removeItem(dashboard.id, item.id)"><Trash2Icon /></Button>
      </div>
      <div class="min-h-0 flex-1">
        <DashboardChart v-if="isChart(item.kind)" class="h-full" :item="asChart(item)" @configure="configure(item)" />
        <component :is="PANEL[item.kind]" v-else :title="titleOf(item)" />
      </div>
    </li>
  </ul>
  <ItemDialog v-model:open="dialogOpen" :item="configuring" @save="(item) => store.updateItem(dashboard.id, item)" />
</template>
