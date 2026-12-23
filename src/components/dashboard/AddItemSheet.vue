<script setup lang="ts">
import { PlusIcon } from '@lucide/vue'
import { computed } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { CHARTS } from '@/config/charts'
import { MAX_ITEMS, PANELS, newItem, type ItemKind } from '@/lib/dashboards'
import { useDashboardsStore } from '@/stores/dashboards'

/** Everything a dashboard can hold. Stays open, so several items can be added in a row. */
const open = defineModel<boolean>('open', { required: true })
const store = useDashboardsStore()

const groups: { title: string; items: readonly { id: ItemKind; title: string; summary: string }[] }[] = [
  { title: 'This month at a glance', items: PANELS },
  { title: 'Visualizations', items: CHARTS.filter((c) => c.group === 'visualizations') },
  { title: 'Reports', items: CHARTS.filter((c) => c.group === 'reports') },
]
const full = computed(() => store.isFull(store.active.id))
const countOf = (kind: ItemKind) => store.active.items.filter((i) => i.kind === kind).length

function add(kind: ItemKind, title: string) {
  if (store.addItem(store.active.id, newItem(kind))) toast.success(`${title} added`)
}
</script>

<template>
  <Sheet v-model:open="open">
    <SheetContent side="right" class="w-[92vw] gap-0 pt-safe pb-safe sm:max-w-md">
      <SheetHeader class="border-b">
        <SheetTitle>Add to {{ store.active.name }}</SheetTitle>
        <SheetDescription>
          {{ full ? `This dashboard is full (${MAX_ITEMS} items).` : 'The same chart can be added more than once, for example one for each account.' }}
        </SheetDescription>
      </SheetHeader>
      <div class="min-h-0 flex-1 space-y-6 overflow-y-auto p-4">
        <section v-for="g in groups" :key="g.title">
          <h3 class="text-muted-foreground mb-2 text-sm font-medium">{{ g.title }}</h3>
          <ul class="divide-y">
            <li v-for="i in g.items" :key="i.id" class="flex items-center gap-3 py-2.5">
              <div class="min-w-0 flex-1">
                <p class="text-sm font-medium">{{ i.title }}</p>
                <p class="text-muted-foreground text-xs">{{ i.summary }}<template v-if="countOf(i.id)"> Added{{ countOf(i.id) > 1 ? ` ${countOf(i.id)} times` : '' }}.</template></p>
              </div>
              <Button size="sm" variant="outline" :disabled="full" :aria-label="`Add ${i.title}`" @click="add(i.id, i.title)">
                <PlusIcon aria-hidden="true" /> Add
              </Button>
            </li>
          </ul>
        </section>
      </div>
    </SheetContent>
  </Sheet>
</template>
