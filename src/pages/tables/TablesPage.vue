<script setup lang="ts">
import {
  type ColumnDef,
  type ColumnFiltersState,
  type RowSelectionState,
  type SortingState,
  type VisibilityState,
  getCoreRowModel,
  getFilteredRowModel,
  getPaginationRowModel,
  getSortedRowModel,
  useVueTable,
} from '@tanstack/vue-table'
import {
  ArrowDownIcon,
  ArrowUpDownIcon,
  ArrowUpIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  Columns3Icon,
  CopyIcon,
  DownloadIcon,
  EllipsisIcon,
  PencilIcon,
  TableIcon,
  Trash2Icon,
} from '@lucide/vue'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import SearchInput from '@/components/forms/SearchInput.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardContent } from '@/components/ui/card'
import { Checkbox } from '@/components/ui/checkbox'
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { useConfirm } from '@/composables/useConfirm'
import { CUSTOMER_STATUSES, demoCustomers, type Customer, type CustomerStatus } from '@/data/customers'
import { downloadText, toCsv } from '@/lib/export'
import { formatCurrency, formatDate } from '@/lib/format'

const confirm = useConfirm()
const data = ref<Customer[]>(demoCustomers())

const STATUS_STYLE: Record<CustomerStatus, string> = {
  active: 'bg-success/15 text-success',
  trial: 'bg-primary/15 text-primary',
  paused: 'bg-warning/15 text-foreground',
  churned: 'bg-muted text-muted-foreground',
}

const columns: ColumnDef<Customer>[] = [
  { id: 'select', size: 40, enableSorting: false, enableHiding: false, enableResizing: false },
  { accessorKey: 'name', header: 'Customer', size: 220 },
  { accessorKey: 'company', header: 'Company', size: 140 },
  { accessorKey: 'plan', header: 'Plan', size: 110 },
  { accessorKey: 'status', header: 'Status', size: 110, filterFn: 'equalsString' },
  { accessorKey: 'seats', header: 'Seats', size: 90 },
  { accessorKey: 'mrr', header: 'MRR', size: 110 },
  { accessorKey: 'joined', header: 'Joined', size: 130 },
  { id: 'actions', size: 56, enableSorting: false, enableHiding: false, enableResizing: false },
]

const sorting = ref<SortingState>([{ id: 'mrr', desc: true }])
const columnFilters = ref<ColumnFiltersState>([])
const columnVisibility = ref<VisibilityState>({ company: true })
const rowSelection = ref<RowSelectionState>({})
const globalFilter = ref('')
const pagination = ref({ pageIndex: 0, pageSize: 10 })

const table = useVueTable({
  get data() {
    return data.value
  },
  columns,
  getRowId: (row) => row.id,
  columnResizeMode: 'onChange',
  enableColumnResizing: true,
  state: {
    get sorting() { return sorting.value },
    get columnFilters() { return columnFilters.value },
    get columnVisibility() { return columnVisibility.value },
    get rowSelection() { return rowSelection.value },
    get globalFilter() { return globalFilter.value },
    get pagination() { return pagination.value },
  },
  onSortingChange: (u) => (sorting.value = typeof u === 'function' ? u(sorting.value) : u),
  onColumnFiltersChange: (u) => (columnFilters.value = typeof u === 'function' ? u(columnFilters.value) : u),
  onColumnVisibilityChange: (u) => (columnVisibility.value = typeof u === 'function' ? u(columnVisibility.value) : u),
  onRowSelectionChange: (u) => (rowSelection.value = typeof u === 'function' ? u(rowSelection.value) : u),
  onGlobalFilterChange: (u) => {
    globalFilter.value = typeof u === 'function' ? u(globalFilter.value) : u
    pagination.value.pageIndex = 0
  },
  onPaginationChange: (u) => (pagination.value = typeof u === 'function' ? u(pagination.value) : u),
  globalFilterFn: (row, _id, value: string) => {
    const q = value.toLowerCase()
    const c = row.original
    return [c.name, c.email, c.company, c.id].some((v) => v.toLowerCase().includes(q))
  },
  getCoreRowModel: getCoreRowModel(),
  getFilteredRowModel: getFilteredRowModel(),
  getSortedRowModel: getSortedRowModel(),
  getPaginationRowModel: getPaginationRowModel(),
})

const statusFilter = computed({
  get: () => (table.getColumn('status')?.getFilterValue() as string | undefined) ?? 'all',
  set: (v: string) => table.getColumn('status')?.setFilterValue(v === 'all' ? undefined : v),
})
const selectedRows = computed(() => table.getSelectedRowModel().rows.map((r) => r.original))
const filteredCount = computed(() => table.getFilteredRowModel().rows.length)

// Editable cells: click the pencil (or double-click) on name/seats to edit inline.
const editing = ref<{ id: string; field: 'name' | 'seats'; value: string } | null>(null)
function startEdit(row: Customer, field: 'name' | 'seats') {
  editing.value = { id: row.id, field, value: String(row[field]) }
}
function commitEdit() {
  const e = editing.value
  if (!e) return
  const row = data.value.find((r) => r.id === e.id)
  if (row) {
    if (e.field === 'name') {
      if (!e.value.trim()) return toast.error('Name cannot be empty')
      row.name = e.value.trim()
    } else {
      const n = Number(e.value)
      if (!Number.isInteger(n) || n < 1 || n > 10000) return toast.error('Seats must be a whole number between 1 and 10,000')
      row.mrr = Math.round((row.mrr / row.seats) * n)
      row.seats = n
    }
    toast.success(`Updated ${row.id}`)
  }
  editing.value = null
}

async function removeRows(rows: Customer[]) {
  const ok = await confirm({
    title: rows.length === 1 ? `Delete ${rows[0]!.name}?` : `Delete ${rows.length} customers?`,
    description: 'Rows are removed from this demo table until you reload the page.',
    confirmLabel: 'Delete',
    destructive: true,
    respectSkipSetting: true,
  })
  if (!ok) return
  const ids = new Set(rows.map((r) => r.id))
  data.value = data.value.filter((r) => !ids.has(r.id))
  rowSelection.value = {}
  toast.success(`Deleted ${rows.length} row${rows.length === 1 ? '' : 's'}`)
}

function setStatus(rows: Customer[], status: CustomerStatus) {
  rows.forEach((r) => (r.status = status))
  rowSelection.value = {}
  toast.success(`Marked ${rows.length} as ${status}`)
}

function duplicate(row: Customer) {
  const copy = { ...row, id: `C-${Math.max(...data.value.map((r) => Number(r.id.slice(2)))) + 1}`, name: `${row.name} (copy)` }
  data.value = [copy, ...data.value]
  toast.success(`Duplicated as ${copy.id}`)
}

async function exportCsv(rows: Customer[]) {
  const csv = toCsv(rows, [
    { header: 'id', value: (r) => r.id },
    { header: 'name', value: (r) => r.name },
    { header: 'email', value: (r) => r.email },
    { header: 'company', value: (r) => r.company },
    { header: 'plan', value: (r) => r.plan },
    { header: 'status', value: (r) => r.status },
    { header: 'seats', value: (r) => r.seats },
    { header: 'mrr', value: (r) => r.mrr },
    { header: 'joined', value: (r) => r.joined },
  ])
  if (!(await downloadText(`customers-${rows.length}.csv`, csv, 'text/csv'))) return
  toast.success(`Exported ${rows.length} rows to CSV`)
}

function resetDemo() {
  data.value = demoCustomers()
  rowSelection.value = {}
  globalFilter.value = ''
  columnFilters.value = []
}

const headerLabel = (id: string) => String(table.getColumn(id)?.columnDef.header ?? id)
</script>

<template>
  <div class="mx-auto w-full max-w-7xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Data Tables" description="TanStack Table: sort, filter, search, paginate, select, resize, edit and export." :icon="TableIcon">
      <template #actions>
        <DemoBadge />
        <Button variant="outline" size="sm" @click="resetDemo">Reset table</Button>
      </template>
    </PageHeader>

    <Card class="gap-0 py-0">
      <CardContent class="space-y-4 p-4">
        <!-- Toolbar -->
        <div class="flex flex-wrap items-center gap-2">
          <SearchInput v-model="globalFilter" class="w-full sm:w-64" placeholder="Search name, email, company…" aria-label="Search customers" />
          <Select v-model="statusFilter">
            <SelectTrigger class="w-36" aria-label="Filter by status"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="all">All statuses</SelectItem>
              <SelectItem v-for="s in CUSTOMER_STATUSES" :key="s" :value="s" class="capitalize">{{ s }}</SelectItem>
            </SelectContent>
          </Select>
          <DropdownMenu>
            <DropdownMenuTrigger as-child>
              <Button variant="outline" class="hidden md:inline-flex"><Columns3Icon class="size-4" /> Columns</Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start">
              <DropdownMenuLabel>Toggle columns</DropdownMenuLabel>
              <DropdownMenuCheckboxItem
                v-for="col in table.getAllColumns().filter((c) => c.getCanHide())"
                :key="col.id"
                :model-value="col.getIsVisible()"
                @update:model-value="(v: boolean) => col.toggleVisibility(v)"
                @select.prevent
              >
                {{ headerLabel(col.id) }}
              </DropdownMenuCheckboxItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <Button variant="outline" class="ml-auto" @click="exportCsv(table.getFilteredRowModel().rows.map((r) => r.original))">
            <DownloadIcon class="size-4" /> Export CSV
          </Button>
        </div>

        <!-- Bulk actions -->
        <div v-if="selectedRows.length" class="bg-primary/5 border-primary/30 flex flex-wrap items-center gap-2 rounded-lg border px-3 py-2 text-sm" role="region" aria-label="Bulk actions">
          <span class="font-medium">{{ selectedRows.length }} selected</span>
          <DropdownMenu>
            <DropdownMenuTrigger as-child><Button size="sm" variant="outline">Set status</Button></DropdownMenuTrigger>
            <DropdownMenuContent>
              <DropdownMenuItem v-for="s in CUSTOMER_STATUSES" :key="s" class="capitalize" @select="setStatus(selectedRows, s)">{{ s }}</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          <Button size="sm" variant="outline" @click="exportCsv(selectedRows)"><DownloadIcon class="size-4" /> Export</Button>
          <Button size="sm" variant="destructive" @click="removeRows(selectedRows)"><Trash2Icon class="size-4" /> Delete</Button>
          <Button size="sm" variant="ghost" class="ml-auto" @click="rowSelection = {}">Clear</Button>
        </div>

        <!-- Desktop table -->
        <div class="hidden overflow-x-auto rounded-lg border md:block">
          <Table :style="{ width: `${table.getTotalSize()}px`, minWidth: '100%' }" class="table-fixed">
            <TableHeader>
              <TableRow v-for="hg in table.getHeaderGroups()" :key="hg.id">
                <TableHead
                  v-for="header in hg.headers"
                  :key="header.id"
                  :style="{ width: `${header.getSize()}px` }"
                  class="group/th relative"
                  :aria-sort="header.column.getIsSorted() === 'asc' ? 'ascending' : header.column.getIsSorted() === 'desc' ? 'descending' : undefined"
                >
                  <Checkbox
                    v-if="header.id === 'select'"
                    :model-value="table.getIsAllPageRowsSelected() ? true : table.getIsSomePageRowsSelected() ? 'indeterminate' : false"
                    aria-label="Select all rows on this page"
                    @update:model-value="(v) => table.toggleAllPageRowsSelected(v === true)"
                  />
                  <button
                    v-else-if="header.column.getCanSort()"
                    type="button"
                    class="hover:text-foreground -ml-1 inline-flex items-center gap-1 rounded px-1"
                    :class="{ 'justify-end': header.id === 'mrr' || header.id === 'seats' }"
                    @click="header.column.toggleSorting(header.column.getIsSorted() === 'asc')"
                  >
                    {{ headerLabel(header.id) }}
                    <ArrowUpIcon v-if="header.column.getIsSorted() === 'asc'" class="size-3.5" />
                    <ArrowDownIcon v-else-if="header.column.getIsSorted() === 'desc'" class="size-3.5" />
                    <ArrowUpDownIcon v-else class="size-3.5 opacity-40" />
                  </button>
                  <span v-else class="sr-only">Actions</span>
                  <div
                    v-if="header.column.getCanResize()"
                    role="separator"
                    aria-orientation="vertical"
                    :aria-label="`Resize ${headerLabel(header.id)} column`"
                    class="bg-border hover:bg-primary absolute top-1/4 right-0 h-1/2 w-1 cursor-col-resize touch-none rounded opacity-0 select-none group-hover/th:opacity-100"
                    :class="{ 'bg-primary opacity-100': header.column.getIsResizing() }"
                    @mousedown="header.getResizeHandler()($event)"
                    @touchstart="header.getResizeHandler()($event)"
                    @dblclick="header.column.resetSize()"
                  />
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              <TableRow v-for="row in table.getRowModel().rows" :key="row.id" :data-state="row.getIsSelected() ? 'selected' : undefined">
                <TableCell v-for="cell in row.getVisibleCells()" :key="cell.id" class="truncate">
                  <Checkbox v-if="cell.column.id === 'select'" :model-value="row.getIsSelected()" :aria-label="`Select ${row.original.name}`" @update:model-value="(v) => row.toggleSelected(v === true)" />
                  <template v-else-if="cell.column.id === 'name'">
                    <form v-if="editing?.id === row.id && editing.field === 'name'" @submit.prevent="commitEdit">
                      <Input v-model="editing.value" class="h-8" aria-label="Customer name" autofocus @blur="commitEdit" @keydown.esc="editing = null" />
                    </form>
                    <div v-else class="group/cell flex items-center gap-1" @dblclick="startEdit(row.original, 'name')">
                      <div class="min-w-0">
                        <p class="truncate font-medium">{{ row.original.name }}</p>
                        <p class="text-muted-foreground truncate text-xs">{{ row.original.email }}</p>
                      </div>
                      <Button variant="ghost" size="icon-xs" class="opacity-0 group-hover/cell:opacity-100 focus-visible:opacity-100" :aria-label="`Edit name of ${row.original.name}`" @click="startEdit(row.original, 'name')"><PencilIcon /></Button>
                    </div>
                  </template>
                  <Badge v-else-if="cell.column.id === 'status'" variant="outline" class="border-transparent capitalize" :class="STATUS_STYLE[row.original.status]">{{ row.original.status }}</Badge>
                  <template v-else-if="cell.column.id === 'seats'">
                    <form v-if="editing?.id === row.id && editing.field === 'seats'" @submit.prevent="commitEdit">
                      <Input v-model="editing.value" class="h-8 w-20" inputmode="numeric" aria-label="Seats" autofocus @blur="commitEdit" @keydown.esc="editing = null" />
                    </form>
                    <button v-else type="button" class="hover:bg-muted rounded px-1.5 tabular-nums" :aria-label="`${row.original.seats} seats, edit`" @click="startEdit(row.original, 'seats')">{{ row.original.seats }}</button>
                  </template>
                  <span v-else-if="cell.column.id === 'mrr'" class="tabular-nums">{{ formatCurrency(row.original.mrr) }}</span>
                  <span v-else-if="cell.column.id === 'joined'" class="tabular-nums">{{ formatDate(row.original.joined) }}</span>
                  <DropdownMenu v-else-if="cell.column.id === 'actions'">
                    <DropdownMenuTrigger as-child>
                      <Button variant="ghost" size="icon-sm" :aria-label="`Actions for ${row.original.name}`"><EllipsisIcon /></Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end">
                      <DropdownMenuItem @select="startEdit(row.original, 'name')"><PencilIcon /> Rename</DropdownMenuItem>
                      <DropdownMenuItem @select="duplicate(row.original)"><CopyIcon /> Duplicate</DropdownMenuItem>
                      <DropdownMenuItem @select="exportCsv([row.original])"><DownloadIcon /> Export row</DropdownMenuItem>
                      <DropdownMenuSeparator />
                      <DropdownMenuItem variant="destructive" @select="removeRows([row.original])"><Trash2Icon /> Delete</DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                  <template v-else>{{ cell.getValue() }}</template>
                </TableCell>
              </TableRow>
              <TableRow v-if="!table.getRowModel().rows.length">
                <TableCell :colspan="table.getVisibleLeafColumns().length" class="text-muted-foreground h-24 text-center">No customers match your filters.</TableCell>
              </TableRow>
            </TableBody>
          </Table>
        </div>

        <!-- Mobile cards: same rows, no horizontal overflow -->
        <ul class="space-y-2 md:hidden">
          <li v-for="row in table.getRowModel().rows" :key="row.id" class="flex items-start gap-3 rounded-lg border p-3" :class="{ 'border-primary bg-primary/5': row.getIsSelected() }">
            <Checkbox class="mt-1" :model-value="row.getIsSelected()" :aria-label="`Select ${row.original.name}`" @update:model-value="(v) => row.toggleSelected(v === true)" />
            <div class="min-w-0 flex-1 space-y-1">
              <div class="flex items-center justify-between gap-2">
                <p class="truncate font-medium">{{ row.original.name }}</p>
                <Badge variant="outline" class="border-transparent capitalize" :class="STATUS_STYLE[row.original.status]">{{ row.original.status }}</Badge>
              </div>
              <p class="text-muted-foreground truncate text-xs">{{ row.original.company }} · {{ row.original.plan }} · {{ row.original.seats }} seats</p>
              <p class="text-sm tabular-nums">{{ formatCurrency(row.original.mrr) }}/mo</p>
            </div>
            <DropdownMenu>
              <DropdownMenuTrigger as-child><Button variant="ghost" size="icon" :aria-label="`Actions for ${row.original.name}`"><EllipsisIcon /></Button></DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem @select="duplicate(row.original)"><CopyIcon /> Duplicate</DropdownMenuItem>
                <DropdownMenuItem variant="destructive" @select="removeRows([row.original])"><Trash2Icon /> Delete</DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </li>
          <li v-if="!table.getRowModel().rows.length" class="text-muted-foreground py-8 text-center text-sm">No customers match your filters.</li>
        </ul>

        <!-- Pagination -->
        <div class="flex flex-wrap items-center justify-between gap-3 text-sm">
          <p class="text-muted-foreground">{{ filteredCount }} of {{ data.length }} customers</p>
          <div class="flex items-center gap-2">
            <Select :model-value="String(pagination.pageSize)" @update:model-value="(v) => table.setPageSize(Number(v))">
              <SelectTrigger size="sm" class="w-28" aria-label="Rows per page"><SelectValue /></SelectTrigger>
              <SelectContent><SelectItem v-for="n in [10, 25, 50]" :key="n" :value="String(n)">{{ n }} / page</SelectItem></SelectContent>
            </Select>
            <span class="tabular-nums">Page {{ pagination.pageIndex + 1 }} of {{ Math.max(1, table.getPageCount()) }}</span>
            <Button variant="outline" size="icon-sm" aria-label="Previous page" :disabled="!table.getCanPreviousPage()" @click="table.previousPage()"><ChevronLeftIcon /></Button>
            <Button variant="outline" size="icon-sm" aria-label="Next page" :disabled="!table.getCanNextPage()" @click="table.nextPage()"><ChevronRightIcon /></Button>
          </div>
        </div>
      </CardContent>
    </Card>
  </div>
</template>
