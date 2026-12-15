<script setup lang="ts">
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Switch } from '@/components/ui/switch'
import { useSettingsStore } from '@/stores/settings'

const store = useSettingsStore()
const CATEGORIES = [
  { id: 'builds', label: 'Builds', hint: 'Build and release status' },
  { id: 'mentions', label: 'Mentions', hint: 'When someone mentions you' },
  { id: 'security', label: 'Security', hint: 'Sign-ins and permission changes' },
  { id: 'product', label: 'Product news', hint: 'New features and tips' },
] as const
</script>

<template>
  <div class="space-y-6">
    <Card>
      <CardHeader>
        <CardTitle class="text-base">Delivery</CardTitle>
        <CardDescription>System notifications use the native Tauri plugin, added in Phase 3.</CardDescription>
      </CardHeader>
      <CardContent class="space-y-5">
        <div class="flex items-center justify-between gap-4">
          <Label for="n-inapp">In-app notifications</Label>
          <Switch id="n-inapp" v-model="store.settings.notifications.inApp" />
        </div>
        <div class="flex items-center justify-between gap-4">
          <Label for="n-sound">Play a sound</Label>
          <Switch id="n-sound" v-model="store.settings.notifications.sound" :disabled="!store.settings.notifications.inApp" />
        </div>
        <div class="flex items-center justify-between gap-4">
          <div>
            <Label for="n-desktop">System notifications</Label>
            <p class="text-muted-foreground text-sm">Preference saved now; delivery arrives with the native plugin.</p>
          </div>
          <Switch id="n-desktop" v-model="store.settings.notifications.desktop" />
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader><CardTitle class="text-base">Categories</CardTitle></CardHeader>
      <CardContent class="space-y-4">
        <div v-for="c in CATEGORIES" :key="c.id" class="flex items-center justify-between gap-4">
          <div>
            <Label :for="`cat-${c.id}`">{{ c.label }}</Label>
            <p class="text-muted-foreground text-sm">{{ c.hint }}</p>
          </div>
          <Switch :id="`cat-${c.id}`" v-model="store.settings.notifications.categories[c.id]" />
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader><CardTitle class="text-base">Email digest</CardTitle></CardHeader>
      <CardContent>
        <RadioGroup v-model="store.settings.notifications.digest" class="flex flex-wrap gap-4" aria-label="Email digest">
          <div v-for="d in ['off', 'daily', 'weekly']" :key="d" class="flex items-center gap-2">
            <RadioGroupItem :id="`digest-${d}`" :value="d" /><Label :for="`digest-${d}`" class="capitalize">{{ d }}</Label>
          </div>
        </RadioGroup>
      </CardContent>
    </Card>
  </div>
</template>
