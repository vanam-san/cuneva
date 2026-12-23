import { useStorage } from '@vueuse/core'
import { defineStore } from 'pinia'
import { computed } from 'vue'
import {
  DASHBOARDS_STORAGE_KEY,
  MAX_DASHBOARDS,
  MAX_ITEMS,
  MAX_NAME,
  defaultDashboards,
  moved,
  newId,
  overviewItems,
  sanitizeDashboards,
  type Dashboard,
  type DashboardItem,
  type DashboardsState,
} from '@/lib/dashboards'
import { appStorage } from '@/services/storage'

/** The user's dashboards, kept in the settings table, so backups carry them. */
export const useDashboardsStore = defineStore('dashboards', () => {
  const state = useStorage<DashboardsState>(DASHBOARDS_STORAGE_KEY, defaultDashboards(), appStorage, {
    // Nothing is written until the user changes something.
    writeDefaults: false,
    serializer: {
      read: (raw) => {
        try {
          return sanitizeDashboards(JSON.parse(raw))
        } catch {
          return defaultDashboards()
        }
      },
      write: (value) => JSON.stringify(value),
    },
  })

  const dashboards = computed(() => state.value.dashboards)
  const active = computed<Dashboard>(() => dashboards.value.find((d) => d.id === state.value.active) ?? dashboards.value[0]!)
  const canAddDashboard = computed(() => dashboards.value.length < MAX_DASHBOARDS)

  const find = (id: string) => dashboards.value.find((d) => d.id === id)
  const isFull = (id: string) => (find(id)?.items.length ?? 0) >= MAX_ITEMS
  const clean = (name: string) => name.trim().slice(0, MAX_NAME) || 'Dashboard'

  function select(id: string) {
    if (find(id)) state.value.active = id
  }

  function insert(name: string, items: DashboardItem[], at: number): string | null {
    if (!canAddDashboard.value) return null
    const id = newId()
    state.value.dashboards.splice(at, 0, { id, name: clean(name), items })
    state.value.active = id
    return id
  }

  const create = (name: string) => insert(name, [], dashboards.value.length)

  function duplicate(id: string): string | null {
    const source = find(id)
    if (!source) return null
    const items = source.items.map((i) => ({ ...i, id: newId() }))
    return insert(`${source.name.slice(0, MAX_NAME - 5)} copy`, items, dashboards.value.indexOf(source) + 1)
  }

  function rename(id: string, name: string) {
    const d = find(id)
    if (d) d.name = clean(name)
  }

  /** The last dashboard stays. */
  function remove(id: string) {
    const index = dashboards.value.findIndex((d) => d.id === id)
    if (index < 0 || dashboards.value.length === 1) return
    state.value.dashboards.splice(index, 1)
    if (state.value.active === id) state.value.active = dashboards.value[Math.max(0, index - 1)]!.id
  }

  function move(id: string, by: number) {
    state.value.dashboards = moved(dashboards.value, dashboards.value.findIndex((d) => d.id === id), by)
  }

  /** Back to the items a new user starts with. */
  function reset(id: string) {
    const d = find(id)
    if (d) d.items = overviewItems()
  }

  function addItem(id: string, item: DashboardItem): boolean {
    const d = find(id)
    if (!d || isFull(id)) return false
    d.items.push(item)
    return true
  }

  function updateItem(id: string, item: DashboardItem) {
    const d = find(id)
    if (d) d.items = d.items.map((i) => (i.id === item.id ? item : i))
  }

  function removeItem(id: string, itemId: string) {
    const d = find(id)
    if (d) d.items = d.items.filter((i) => i.id !== itemId)
  }

  function moveItem(id: string, itemId: string, by: number) {
    const d = find(id)
    if (d) d.items = moved(d.items, d.items.findIndex((i) => i.id === itemId), by)
  }

  return { dashboards, active, canAddDashboard, isFull, select, create, duplicate, rename, remove, move, reset, addItem, updateItem, removeItem, moveItem }
})
