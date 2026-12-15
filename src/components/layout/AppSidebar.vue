<script setup lang="ts">
import { ChevronRightIcon } from '@lucide/vue'
import { RouterLink } from 'vue-router'
import AppLogo from '@/components/shared/AppLogo.vue'
import { Badge } from '@/components/ui/badge'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuAction,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarMenuSub,
  SidebarMenuSubButton,
  SidebarMenuSubItem,
  SidebarRail,
} from '@/components/ui/sidebar'
import { NAV_GROUPS, childPath } from '@/config/navigation'
import { useActiveSection } from '@/composables/useActiveSection'

const { section: active, slug: activeSlug } = useActiveSection()
const appVersion = __APP_VERSION__
</script>

<template>
  <Sidebar collapsible="icon" variant="sidebar">
    <SidebarHeader>
      <SidebarMenu>
        <SidebarMenuItem>
          <SidebarMenuButton size="lg" as-child tooltip="Tauri Vue UI Template">
            <RouterLink to="/">
              <AppLogo :size="32" />
              <div class="grid flex-1 text-left leading-tight">
                <span class="truncate font-semibold">UI Template</span>
                <span class="text-muted-foreground truncate text-xs">Tauri + Vue template</span>
              </div>
            </RouterLink>
          </SidebarMenuButton>
        </SidebarMenuItem>
      </SidebarMenu>
    </SidebarHeader>

    <SidebarContent class="scrollbar-thin">
      <SidebarGroup v-for="group in NAV_GROUPS" :key="group.id">
        <SidebarGroupLabel>{{ group.title }}</SidebarGroupLabel>
        <SidebarMenu>
          <template v-for="section in group.sections" :key="section.id">
            <Collapsible
              v-if="section.children?.length"
              as-child
              :default-open="active?.id === section.id"
              class="group/collapsible"
            >
              <SidebarMenuItem>
                <SidebarMenuButton as-child :tooltip="section.title" :is-active="active?.id === section.id && !activeSlug">
                  <RouterLink :to="section.path">
                    <component :is="section.icon" />
                    <span>{{ section.title }}</span>
                  </RouterLink>
                </SidebarMenuButton>
                <CollapsibleTrigger as-child>
                  <SidebarMenuAction
                    class="data-[state=open]:rotate-90 transition-transform"
                    :aria-label="`Toggle ${section.title} pages`"
                  >
                    <ChevronRightIcon />
                  </SidebarMenuAction>
                </CollapsibleTrigger>
                <CollapsibleContent>
                  <SidebarMenuSub>
                    <SidebarMenuSubItem v-for="child in section.children" :key="child.slug">
                      <SidebarMenuSubButton
                        as-child
                        :is-active="active?.id === section.id && activeSlug === child.slug"
                      >
                        <RouterLink :to="childPath(section, child.slug)">
                          <span>{{ child.title }}</span>
                        </RouterLink>
                      </SidebarMenuSubButton>
                    </SidebarMenuSubItem>
                  </SidebarMenuSub>
                </CollapsibleContent>
              </SidebarMenuItem>
            </Collapsible>

            <SidebarMenuItem v-else>
              <SidebarMenuButton as-child :tooltip="section.title" :is-active="active?.id === section.id">
                <RouterLink :to="section.path">
                  <component :is="section.icon" />
                  <span>{{ section.title }}</span>
                  <Badge v-if="section.badge" variant="secondary" class="ml-auto h-5 px-1.5 text-[10px]">
                    {{ section.badge }}
                  </Badge>
                </RouterLink>
              </SidebarMenuButton>
            </SidebarMenuItem>
          </template>
        </SidebarMenu>
      </SidebarGroup>
    </SidebarContent>

    <SidebarFooter>
      <RouterLink
        to="/settings/updates"
        class="text-muted-foreground hover:text-foreground flex items-center gap-2 rounded-md px-2 py-1.5 text-xs transition-colors group-data-[collapsible=icon]:justify-center group-data-[collapsible=icon]:px-0"
        :title="`Version ${appVersion}`"
      >
        <span class="size-2 shrink-0 rounded-full bg-success" aria-hidden="true" />
        <span class="truncate group-data-[collapsible=icon]:hidden">Version {{ appVersion }}</span>
      </RouterLink>
    </SidebarFooter>
    <SidebarRail />
  </Sidebar>
</template>
