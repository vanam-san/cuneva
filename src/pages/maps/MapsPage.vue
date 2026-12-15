<script setup lang="ts">
import 'leaflet/dist/leaflet.css'
import L from 'leaflet'
import { MapIcon, MapPinIcon, WifiOffIcon } from '@lucide/vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import SearchInput from '@/components/forms/SearchInput.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Badge } from '@/components/ui/badge'
import { PLACES, type Place } from '@/data/locations'
import { cssVarColor } from '@/lib/cssColor'

const host = ref<HTMLElement>()
const query = ref('')
const selected = ref<string | null>(null)
const tilesFailed = ref(false)
const filtered = computed(() => PLACES.filter((p) => `${p.name} ${p.city} ${p.category}`.toLowerCase().includes(query.value.toLowerCase())))

let map: L.Map | undefined
const markers = new Map<string, L.CircleMarker>()

function focus(place: Place) {
  selected.value = place.id
  map?.flyTo([place.lat, place.lng], 6, { duration: 0.8 })
  markers.get(place.id)?.openPopup()
}

onMounted(() => {
  map = L.map(host.value!, { worldCopyJump: true }).setView([30, 10], 2)
  L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
    maxZoom: 18,
    attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors',
  })
    .on('tileerror', () => (tilesFailed.value = true))
    .on('tileload', () => (tilesFailed.value = false))
    .addTo(map)
  const color = cssVarColor('--primary')
  for (const p of PLACES) {
    const marker = L.circleMarker([p.lat, p.lng], { radius: 8, color: '#fff', weight: 2, fillColor: color, fillOpacity: 1 })
      .bindPopup(`<strong>${p.name}</strong><br>${p.city} · ${p.category}`)
      .on('click', () => (selected.value = p.id))
      .addTo(map)
    markers.set(p.id, marker)
  }
})
watch(filtered, (list) => {
  const ids = new Set(list.map((p) => p.id))
  markers.forEach((m, id) => (ids.has(id) ? m.addTo(map!) : m.remove()))
})
onBeforeUnmount(() => map?.remove())
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-4 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Maps" description="Leaflet with OpenStreetMap tiles. No API key required." :icon="MapIcon" />

    <Alert v-if="tilesFailed">
      <WifiOffIcon />
      <AlertTitle>Map tiles could not be loaded</AlertTitle>
      <AlertDescription>You may be offline. Markers and the location list still work.</AlertDescription>
    </Alert>

    <div class="grid gap-4 lg:grid-cols-[1fr_18rem]">
      <div ref="host" class="z-0 h-[55dvh] min-h-80 rounded-xl border lg:h-[calc(100dvh-14rem)]" role="application" aria-label="Interactive map" />
      <aside class="space-y-3" aria-label="Locations">
        <SearchInput v-model="query" placeholder="Filter locations…" aria-label="Filter locations" />
        <ul class="divide-y rounded-xl border">
          <li v-for="p in filtered" :key="p.id">
            <button type="button" class="hover:bg-muted/50 flex w-full items-center gap-3 p-3 text-left" :class="{ 'bg-muted': selected === p.id }" @click="focus(p)">
              <MapPinIcon class="text-primary size-4 shrink-0" />
              <span class="min-w-0 flex-1">
                <span class="block truncate text-sm font-medium">{{ p.name }}</span>
                <span class="text-muted-foreground block text-xs">{{ p.city }}</span>
              </span>
              <Badge variant="secondary" class="capitalize">{{ p.category }}</Badge>
            </button>
          </li>
          <li v-if="!filtered.length" class="text-muted-foreground p-4 text-center text-sm">No locations match.</li>
        </ul>
      </aside>
    </div>
  </div>
</template>
