<script setup lang="ts">
import { CheckIcon, MonitorIcon, MoonIcon, RotateCcwIcon, SunIcon } from '@lucide/vue'
import { computed } from 'vue'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import { IS_MOBILE_BUILD } from '@/composables/usePlatform'
import { ACCENTS, RADII, THEME_MODES, type ThemeMode } from '@/config/appearance'
import { useAppearanceStore } from '@/stores/appearance'

const appearance = useAppearanceStore()

const modeMeta: Record<ThemeMode, { label: string; icon: unknown }> = {
  light: { label: 'Light', icon: SunIcon },
  dark: { label: 'Dark', icon: MoonIcon },
  system: { label: 'System', icon: MonitorIcon },
}

const radius = computed({
  get: () => [appearance.radius],
  set: (value: number[] | undefined) => {
    if (value?.[0] !== undefined) appearance.setRadius(value[0])
  },
})

function reset() {
  appearance.reset()
  toast.success('Appearance reset to defaults')
}
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="text-base">Theme</CardTitle>
        <CardDescription>System follows your operating system and updates automatically.</CardDescription>
      </CardHeader>
      <CardContent>
        <div class="grid grid-cols-[repeat(auto-fit,minmax(4rem,1fr))] gap-3" role="radiogroup" aria-label="Theme">
          <button
            v-for="mode in THEME_MODES"
            :key="mode"
            type="button"
            role="radio"
            :aria-checked="appearance.mode === mode"
            class="group focus-visible:ring-ring/50 rounded-lg border p-2 text-left transition-colors outline-none focus-visible:ring-[3px] aria-checked:border-primary aria-checked:ring-primary/30 aria-checked:ring-2"
            @click="appearance.setMode(mode)"
          >
            <!-- Miniature preview of the theme. -->
            <div
              class="mb-2 aspect-[4/3] overflow-hidden rounded-md border"
              :class="{
                'bg-white': mode === 'light',
                'bg-zinc-900': mode === 'dark',
                'bg-gradient-to-r from-white from-50% to-zinc-900 to-50%': mode === 'system',
              }"
              aria-hidden="true"
            >
              <div class="flex h-full gap-1 p-1.5">
                <div class="w-1/4 rounded-sm" :class="mode === 'dark' ? 'bg-zinc-800' : 'bg-zinc-100'" />
                <div class="flex flex-1 flex-col gap-1">
                  <div class="bg-primary h-2 w-2/3 rounded-sm" />
                  <div class="h-2 w-full rounded-sm" :class="mode === 'dark' ? 'bg-zinc-700' : 'bg-zinc-200'" />
                  <div class="h-2 w-4/5 rounded-sm" :class="mode === 'dark' ? 'bg-zinc-700' : 'bg-zinc-200'" />
                </div>
              </div>
            </div>
            <span class="flex flex-wrap items-center gap-x-1.5 text-sm font-medium">
              <component :is="modeMeta[mode].icon" class="size-4" />
              {{ modeMeta[mode].label }}
            </span>
          </button>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Accent color</CardTitle>
        <CardDescription>Used for primary actions, focus rings, active navigation and charts.</CardDescription>
      </CardHeader>
      <CardContent>
        <div class="flex flex-wrap gap-3" role="radiogroup" aria-label="Accent color">
          <button
            v-for="accent in ACCENTS"
            :key="accent.id"
            type="button"
            role="radio"
            :aria-checked="appearance.accent === accent.id"
            class="focus-visible:ring-ring/50 flex h-10 items-center gap-2 rounded-full border py-1 pr-3.5 pl-1 text-sm outline-none focus-visible:ring-[3px] aria-checked:border-foreground/40"
            @click="appearance.setAccent(accent.id)"
          >
            <span class="grid size-8 place-items-center rounded-full text-white" :style="{ backgroundColor: accent.swatch }">
              <CheckIcon v-if="appearance.accent === accent.id" class="size-4" />
            </span>
            {{ accent.label }}
          </button>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Corner radius</CardTitle>
        <CardDescription>Applied to cards, inputs, buttons and overlays.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex items-center gap-4">
          <Slider v-model="radius" :min="0" :max="1" :step="0.05" class="flex-1" aria-label="Corner radius" />
          <span class="text-muted-foreground w-16 text-right font-mono text-sm tabular-nums">{{ appearance.radius.toFixed(2) }}rem</span>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button
            v-for="r in RADII"
            :key="r"
            size="sm"
            :variant="appearance.radius === r ? 'default' : 'outline'"
            @click="appearance.setRadius(r)"
          >
            {{ r }}
          </Button>
        </div>
        <div class="flex flex-wrap items-center gap-3">
          <Button>Primary</Button>
          <Button variant="secondary">Secondary</Button>
          <Button variant="outline">Outline</Button>
          <div class="bg-muted h-9 w-24 rounded-md border" aria-hidden="true" />
        </div>
      </CardContent>
    </Card>

    <!-- The Android app always uses the phone and tablet layout, which has no sidebar. -->
    <Card v-if="!IS_MOBILE_BUILD">
      <CardHeader>
        <CardTitle class="text-base">Layout</CardTitle>
      </CardHeader>
      <CardContent class="flex items-center justify-between gap-4">
        <div>
          <Label for="sidebar-open">Expanded sidebar</Label>
          <p class="text-muted-foreground text-xs">Wide browser windows only. Toggle any time with Ctrl+B.</p>
        </div>
        <Switch id="sidebar-open" v-model="appearance.sidebarOpen" />
      </CardContent>
    </Card>

    <div class="flex justify-end">
      <Button variant="outline" @click="reset">
        <RotateCcwIcon class="size-4" />
        Reset appearance
      </Button>
    </div>
  </div>
</template>
