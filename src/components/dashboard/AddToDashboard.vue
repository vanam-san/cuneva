<script setup lang="ts">
import { LayoutDashboardIcon } from '@lucide/vue'
import { ref } from 'vue'
import { toast } from 'vue-sonner'
import ItemDialog from '@/components/dashboard/ItemDialog.vue'
import { Button } from '@/components/ui/button'
import type { ChartId } from '@/config/charts'
import { kindInfo, newItem, type DashboardItem } from '@/lib/dashboards'
import type { PeriodId } from '@/lib/period'
import { useDashboardsStore } from '@/stores/dashboards'

/** Puts a chart, with the filters it has now, on one of the dashboards. */
const props = defineProps<{ chart: ChartId; period?: PeriodId; account?: string; detail?: boolean }>()

const store = useDashboardsStore()
const open = ref(false)
const item = ref<DashboardItem | null>(null)

function start() {
  item.value = newItem(props.chart, { period: props.period, account: props.account, detail: props.detail })
  open.value = true
}

function add(added: DashboardItem, dashboard: string) {
  if (!store.addItem(dashboard, added)) return
  toast.success(`Added to ${store.dashboards.find((d) => d.id === dashboard)?.name}`, { description: added.title || kindInfo(added.kind).title })
}
</script>

<template>
  <Button variant="outline" size="sm" :aria-label="`Add ${kindInfo(chart).title} to a dashboard`" @click="start">
    <LayoutDashboardIcon aria-hidden="true" /> Add
  </Button>
  <ItemDialog v-model:open="open" :item="item" choose @save="add" />
</template>
