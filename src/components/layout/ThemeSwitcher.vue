<script setup lang="ts">
import { MonitorIcon, MoonIcon, PaletteIcon, SunIcon } from '@lucide/vue'
import { computed } from 'vue'
import { useRouter } from 'vue-router'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { ACCENTS, isThemeMode } from '@/config/appearance'
import { useAppearanceStore } from '@/stores/appearance'

const appearance = useAppearanceStore()
const router = useRouter()

const modes = [
  { value: 'light', label: 'Light', icon: SunIcon },
  { value: 'dark', label: 'Dark', icon: MoonIcon },
  { value: 'system', label: 'System', icon: MonitorIcon },
] as const

const mode = computed({
  get: () => appearance.mode,
  set: (value: unknown) => {
    if (isThemeMode(value)) appearance.setMode(value)
  },
})
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button variant="ghost" size="icon" aria-label="Change theme">
        <SunIcon class="size-[1.1rem] scale-100 rotate-0 transition-transform dark:scale-0 dark:-rotate-90" />
        <MoonIcon class="absolute size-[1.1rem] scale-0 rotate-90 transition-transform dark:scale-100 dark:rotate-0" />
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="w-52">
      <DropdownMenuLabel>Theme</DropdownMenuLabel>
      <DropdownMenuRadioGroup v-model="mode">
        <DropdownMenuRadioItem v-for="m in modes" :key="m.value" :value="m.value">
          <component :is="m.icon" class="size-4" />
          {{ m.label }}
        </DropdownMenuRadioItem>
      </DropdownMenuRadioGroup>
      <DropdownMenuSeparator />
      <DropdownMenuLabel>Accent</DropdownMenuLabel>
      <div class="grid grid-cols-8 gap-1 px-2 pb-2" role="radiogroup" aria-label="Accent color">
        <button
          v-for="a in ACCENTS"
          :key="a.id"
          type="button"
          role="radio"
          :aria-checked="appearance.accent === a.id"
          :aria-label="a.label"
          :title="a.label"
          class="ring-offset-popover focus-visible:ring-ring size-5 rounded-full outline-none focus-visible:ring-2 focus-visible:ring-offset-2 aria-checked:ring-2 aria-checked:ring-offset-2"
          :style="{ backgroundColor: a.swatch, '--tw-ring-color': a.swatch }"
          @click="appearance.setAccent(a.id)"
        />
      </div>
      <DropdownMenuSeparator />
      <DropdownMenuItem @select="router.push('/settings/appearance')">
        <PaletteIcon class="size-4" />
        Customize appearance…
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>
