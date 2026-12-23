<script setup lang="ts">
import { ChevronRightIcon } from '@lucide/vue'
import { watch } from 'vue'
import { RouterLink } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '@/components/ui/sheet'
import { NAV_GROUPS, childPath } from '@/config/navigation'
import { useActiveSection } from '@/composables/useActiveSection'
import { swipeListeners } from '@/composables/useSwipe'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const { section: active, slug: activeSlug } = useActiveSection()
const appVersion = __APP_VERSION__

const close = () => (ui.mobileDrawerOpen = false)
// Swipe left to close, from the menu or the dimmed page beside it (which lies outside the sheet).
const swipeAway = swipeListeners('left', close, { ignoreOverlays: true })
watch(
  () => ui.mobileDrawerOpen,
  (open, _, onCleanup) => {
    if (!open) return
    const root = document.documentElement
    const entries = Object.entries(swipeAway) as [string, (e: Event) => void][]
    for (const [name, listener] of entries) root.addEventListener(name, listener, { passive: true })
    onCleanup(() => entries.forEach(([name, listener]) => root.removeEventListener(name, listener)))
  },
)
</script>

<template>
  <Sheet v-model:open="ui.mobileDrawerOpen">
    <SheetContent side="left" class="flex w-[86vw] max-w-80 flex-col gap-0 p-0 pt-safe pb-safe">
      <SheetHeader class="flex-row items-center gap-3 border-b px-4 py-4">
        <AppLogo :size="34" />
        <div class="text-left">
          <SheetTitle>Cuneva</SheetTitle>
          <SheetDescription class="text-xs">Version {{ appVersion }}</SheetDescription>
        </div>
      </SheetHeader>
      <ScrollArea class="min-h-0 flex-1">
        <nav class="space-y-5 px-3 py-4" aria-label="Main navigation">
          <div v-for="group in NAV_GROUPS" :key="group.id">
            <p class="text-muted-foreground px-3 pb-1.5 text-xs font-medium tracking-wide uppercase">
              {{ group.title }}
            </p>
            <ul class="space-y-0.5">
              <li v-for="section in group.sections" :key="section.id">
                <Collapsible v-if="section.children?.length" :default-open="active?.id === section.id">
                  <div class="flex items-center">
                    <RouterLink
                      :to="section.path"
                      class="flex min-h-11 flex-1 items-center gap-3 rounded-lg px-3 text-[15px]"
                      :class="active?.id === section.id ? 'bg-accent text-accent-foreground font-medium' : 'hover:bg-muted'"
                      @click="close"
                    >
                      <component :is="section.icon" class="size-5" />
                      {{ section.title }}
                    </RouterLink>
                    <CollapsibleTrigger
                      class="hover:bg-muted grid size-11 place-items-center rounded-lg data-[state=open]:[&>svg]:rotate-90"
                      :aria-label="`Show ${section.title} pages`"
                    >
                      <ChevronRightIcon class="size-4 transition-transform" />
                    </CollapsibleTrigger>
                  </div>
                  <CollapsibleContent>
                    <ul class="border-border ml-6 space-y-0.5 border-l py-1 pl-3">
                      <li v-for="child in section.children" :key="child.slug">
                        <RouterLink
                          :to="childPath(section, child.slug)"
                          class="flex min-h-10 items-center rounded-md px-3 text-sm"
                          :class="active?.id === section.id && activeSlug === child.slug ? 'text-primary font-medium' : 'text-muted-foreground'"
                          @click="close"
                        >
                          {{ child.title }}
                        </RouterLink>
                      </li>
                    </ul>
                  </CollapsibleContent>
                </Collapsible>
                <RouterLink
                  v-else
                  :to="section.path"
                  class="flex min-h-11 items-center gap-3 rounded-lg px-3 text-[15px]"
                  :class="active?.id === section.id ? 'bg-accent text-accent-foreground font-medium' : 'hover:bg-muted'"
                  @click="close"
                >
                  <component :is="section.icon" class="size-5" />
                  {{ section.title }}
                  <span v-if="section.badge" class="bg-secondary ml-auto rounded px-1.5 text-[10px]">{{ section.badge }}</span>
                </RouterLink>
              </li>
            </ul>
          </div>
        </nav>
      </ScrollArea>
    </SheetContent>
  </Sheet>
</template>
