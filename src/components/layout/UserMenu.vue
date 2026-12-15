<script setup lang="ts">
import { KeyboardIcon, LogInIcon, LogOutIcon, SettingsIcon, UserIcon } from '@lucide/vue'
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { toast } from 'vue-sonner'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useSessionStore } from '@/stores/session'
import { useUiStore } from '@/stores/ui'

const router = useRouter()
const ui = useUiStore()
const session = useSessionStore()
const user = computed(() => session.session.user)
const initials = computed(() => (user.value?.name ?? '?').split(/\s+/).map((p) => p[0]).join('').slice(0, 2).toUpperCase())

function signOut() {
  session.signOut()
  toast.info('Signed out of the demo session', { description: 'Demo authentication only. No real account is involved.' })
  router.push('/auth/login')
}
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button variant="ghost" size="icon" class="rounded-full" :aria-label="user ? `${initials}, open profile menu` : 'Open profile menu'">
        <Avatar class="size-8">
          <AvatarFallback class="bg-primary/15 text-primary text-xs font-semibold">{{ user ? initials : '' }}<UserIcon v-if="!user" class="size-4" /></AvatarFallback>
        </Avatar>
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="w-60">
      <DropdownMenuLabel class="font-normal">
        <template v-if="user">
          <p class="truncate text-sm font-medium">{{ user.name }}</p>
          <p class="text-muted-foreground truncate text-xs">{{ user.email }}</p>
        </template>
        <p v-else class="text-sm">Not signed in (demo)</p>
      </DropdownMenuLabel>
      <DropdownMenuSeparator />
      <DropdownMenuGroup>
        <DropdownMenuItem v-if="user" @select="router.push('/auth/profile')">
          <UserIcon class="size-4" />
          Profile
        </DropdownMenuItem>
        <DropdownMenuItem @select="router.push('/settings/general')">
          <SettingsIcon class="size-4" />
          Settings
        </DropdownMenuItem>
        <DropdownMenuItem @select="ui.commandPaletteOpen = true">
          <KeyboardIcon class="size-4" />
          Command palette
          <DropdownMenuShortcut>Ctrl K</DropdownMenuShortcut>
        </DropdownMenuItem>
      </DropdownMenuGroup>
      <DropdownMenuSeparator />
      <DropdownMenuItem v-if="user" @select="signOut">
        <LogOutIcon class="size-4" />
        Sign out (demo)
      </DropdownMenuItem>
      <DropdownMenuItem v-else @select="router.push('/auth/login')">
        <LogInIcon class="size-4" />
        Sign in (demo)
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
