<script setup lang="ts">
import { BellIcon, BellOffIcon, CheckCheckIcon, CircleAlertIcon, CircleCheckIcon, InfoIcon, TriangleAlertIcon, XIcon } from '@lucide/vue'
import { Button } from '@/components/ui/button'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useNotificationsStore, type NotificationKind } from '@/stores/notifications'
import { formatRelativeTime } from '@/utils/time'

const store = useNotificationsStore()

const icons: Record<NotificationKind, { icon: unknown; class: string }> = {
  info: { icon: InfoIcon, class: 'text-primary' },
  success: { icon: CircleCheckIcon, class: 'text-success' },
  warning: { icon: TriangleAlertIcon, class: 'text-warning' },
  error: { icon: CircleAlertIcon, class: 'text-destructive' },
}
</script>

<template>
  <Popover>
    <PopoverTrigger as-child>
      <Button
        variant="ghost"
        size="icon"
        class="relative"
        :aria-label="store.unreadCount ? `Notifications, ${store.unreadCount} unread` : 'Notifications'"
      >
        <BellIcon class="size-[1.1rem]" />
        <span
          v-if="store.unreadCount"
          class="bg-primary text-primary-foreground absolute top-1 right-1 grid min-w-4 place-items-center rounded-full px-1 text-[10px] leading-4 font-semibold"
        >
          {{ store.unreadCount }}
        </span>
      </Button>
    </PopoverTrigger>
    <PopoverContent align="end" class="w-[min(22rem,calc(100vw-1rem))] p-0">
      <div class="flex items-center justify-between border-b px-4 py-3">
        <div>
          <p class="text-sm font-semibold">Notifications</p>
          <p class="text-muted-foreground text-xs">{{ store.unreadCount }} unread · demo data</p>
        </div>
        <Button
          variant="ghost"
          size="sm"
          :disabled="!store.unreadCount"
          @click="store.markAllRead()"
        >
          <CheckCheckIcon class="size-4" />
          Mark all read
        </Button>
      </div>

      <div v-if="!store.items.length" class="flex flex-col items-center gap-2 px-4 py-10 text-center">
        <BellOffIcon class="text-muted-foreground size-8" />
        <p class="text-sm font-medium">You're all caught up</p>
        <Button variant="outline" size="sm" @click="store.resetDemo()">Restore demo notifications</Button>
      </div>

      <ScrollArea v-else class="max-h-96">
        <ul class="divide-y">
          <li
            v-for="n in store.items"
            :key="n.id"
            class="group hover:bg-muted/50 relative flex gap-3 px-4 py-3"
            :class="{ 'bg-primary/[0.03]': !n.read }"
          >
            <component :is="icons[n.kind].icon" class="mt-0.5 size-4 shrink-0" :class="icons[n.kind].class" />
            <button type="button" class="min-w-0 flex-1 text-left outline-none" @click="store.markRead(n.id)">
              <p class="flex items-center gap-2 text-sm font-medium">
                {{ n.title }}
                <span v-if="!n.read" class="bg-primary size-1.5 rounded-full" aria-label="Unread" />
              </p>
              <p class="text-muted-foreground text-xs">{{ n.body }}</p>
              <p class="text-muted-foreground/80 mt-1 text-[11px]">{{ formatRelativeTime(n.createdAt) }}</p>
            </button>
            <Button
              variant="ghost"
              size="icon"
              class="size-7 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
              :aria-label="`Dismiss ${n.title}`"
              @click="store.remove(n.id)"
            >
              <XIcon class="size-3.5" />
            </Button>
          </li>
        </ul>
      </ScrollArea>

      <div v-if="store.items.length" class="border-t p-2">
        <Button variant="ghost" size="sm" class="w-full" @click="store.clear()">Clear all</Button>
      </div>
    </PopoverContent>
  </Popover>
</template>
