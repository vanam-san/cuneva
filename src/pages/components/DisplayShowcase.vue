<script setup lang="ts">
import { ChevronsUpDownIcon, CircleAlertIcon, InboxIcon, InfoIcon, PlusIcon, RocketIcon, SearchXIcon, TerminalIcon } from '@lucide/vue'
import { computed, onBeforeUnmount, ref } from 'vue'
import { toast } from 'vue-sonner'
import DemoBlock from '@/components/showcase/DemoBlock.vue'
import ShowcaseToc from '@/components/showcase/ShowcaseToc.vue'
import { Accordion, AccordionContent, AccordionItem, AccordionTrigger } from '@/components/ui/accordion'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Avatar, AvatarFallback, AvatarImage } from '@/components/ui/avatar'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible'
import { Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Progress } from '@/components/ui/progress'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { Switch } from '@/components/ui/switch'
import { Table, TableBody, TableCaption, TableCell, TableFooter, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { demoPerson } from '@/data/dashboard'
import { formatCurrency } from '@/lib/format'

const people = Array.from({ length: 6 }, (_, i) => demoPerson(3000 + i))

const progress = ref(35)
const running = ref(false)
let timer: ReturnType<typeof setInterval> | undefined
function runProgress() {
  progress.value = 0
  running.value = true
  clearInterval(timer)
  timer = setInterval(() => {
    progress.value = Math.min(100, progress.value + 7)
    if (progress.value >= 100) {
      clearInterval(timer)
      running.value = false
      toast.success('Upload complete (simulated)')
    }
  }, 180)
}
onBeforeUnmount(() => clearInterval(timer))

const skeletonLoading = ref(true)
const emptyQuery = ref('quantum flux')
const collapsibleOpen = ref(false)
const popoverWidth = ref('100%')
const popoverHeight = ref('25px')
const invoices = [
  { id: 'INV001', status: 'Paid', method: 'Credit card', amount: 250 },
  { id: 'INV002', status: 'Pending', method: 'PayPal', amount: 150 },
  { id: 'INV003', status: 'Unpaid', method: 'Bank transfer', amount: 350 },
  { id: 'INV004', status: 'Paid', method: 'Credit card', amount: 450 },
]
const invoiceTotal = computed(() => invoices.reduce((s, i) => s + i.amount, 0))
</script>

<template>
  <div class="space-y-6">
    <ShowcaseToc :items="['Cards', 'Badges', 'Avatars', 'Progress bars', 'Skeleton loaders', 'Separators', 'Alerts', 'Empty states', 'Tooltips', 'Popovers', 'Accordions', 'Collapsible panels', 'Tabs', 'Tables']" />

    <DemoBlock title="Cards">
      <div class="grid w-full gap-4 md:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Create project</CardTitle>
            <CardDescription>Deploy your new project in one click.</CardDescription>
            <CardAction><Badge variant="secondary">New</Badge></CardAction>
          </CardHeader>
          <CardContent class="space-y-2">
            <Label for="card-name">Name</Label>
            <Input id="card-name" placeholder="my-app" />
          </CardContent>
          <CardFooter class="justify-end gap-2">
            <Button variant="outline">Cancel</Button>
            <Button @click="toast.success('Project created (demo)')">Create</Button>
          </CardFooter>
        </Card>
        <Card class="from-primary/15 to-card bg-gradient-to-br">
          <CardHeader>
            <CardDescription>Monthly recurring revenue</CardDescription>
            <CardTitle class="text-3xl tabular-nums">{{ formatCurrency(48920) }}</CardTitle>
          </CardHeader>
          <CardContent class="text-muted-foreground text-sm">Up 12.4% from last month. Stat card variant.</CardContent>
        </Card>
      </div>
    </DemoBlock>

    <DemoBlock title="Badges">
      <Badge>Default</Badge>
      <Badge variant="secondary">Secondary</Badge>
      <Badge variant="destructive">Destructive</Badge>
      <Badge variant="outline">Outline</Badge>
      <Badge class="bg-success/15 text-success border-transparent">Success</Badge>
      <Badge class="bg-warning/15 border-transparent">Warning</Badge>
      <Badge variant="secondary" class="gap-1"><RocketIcon class="size-3" /> With icon</Badge>
      <Badge class="h-5 min-w-5 rounded-full px-1 tabular-nums">8</Badge>
    </DemoBlock>

    <DemoBlock title="Avatars" description="Image, initials fallback, sizes and a stacked group.">
      <Avatar class="size-12"><AvatarImage src="/favicon.svg" alt="UI Template logo" /><AvatarFallback>UT</AvatarFallback></Avatar>
      <Avatar v-for="(s, i) in ['size-6', 'size-8', 'size-10']" :key="s" :class="s"><AvatarFallback class="text-xs">{{ people[i]!.initials }}</AvatarFallback></Avatar>
      <Avatar><AvatarImage src="/does-not-exist.png" alt="Missing image" /><AvatarFallback>?</AvatarFallback></Avatar>
      <div class="flex -space-x-2">
        <Avatar v-for="p in people.slice(0, 4)" :key="p.email" class="ring-background ring-2"><AvatarFallback class="text-xs">{{ p.initials }}</AvatarFallback></Avatar>
        <Avatar class="ring-background ring-2"><AvatarFallback class="text-xs">+{{ people.length - 4 }}</AvatarFallback></Avatar>
      </div>
    </DemoBlock>

    <DemoBlock title="Progress bars">
      <div class="w-full max-w-md space-y-3">
        <Progress :model-value="progress" aria-label="Upload progress" />
        <div class="flex items-center justify-between text-sm">
          <span class="tabular-nums">{{ progress }}%</span>
          <Button size="sm" :disabled="running" @click="runProgress">{{ running ? 'Uploading…' : 'Simulate upload' }}</Button>
        </div>
        <Progress :model-value="null" aria-label="Indeterminate" class="opacity-60" />
        <p class="text-muted-foreground text-xs">Bottom bar: no value (indeterminate state).</p>
      </div>
    </DemoBlock>

    <DemoBlock title="Skeleton loaders">
      <div class="flex w-full max-w-md items-center gap-4">
        <template v-if="skeletonLoading">
          <Skeleton class="size-12 rounded-full" />
          <div class="flex-1 space-y-2"><Skeleton class="h-4 w-3/4" /><Skeleton class="h-4 w-1/2" /></div>
        </template>
        <template v-else>
          <Avatar class="size-12"><AvatarFallback>{{ people[0]!.initials }}</AvatarFallback></Avatar>
          <div><p class="font-medium">{{ people[0]!.name }}</p><p class="text-muted-foreground text-sm">{{ people[0]!.email }}</p></div>
        </template>
      </div>
      <template #controls>
        <div class="flex items-center justify-between"><Label for="sk">Loading</Label><Switch id="sk" v-model="skeletonLoading" /></div>
      </template>
    </DemoBlock>

    <DemoBlock title="Separators">
      <div class="w-full max-w-sm">
        <p class="font-medium">Tauri Vue UI Template</p>
        <p class="text-muted-foreground text-sm">A cross-platform component library.</p>
        <Separator class="my-4" />
        <div class="flex h-5 items-center gap-4 text-sm">
          <span>Docs</span><Separator orientation="vertical" /><span>Source</span><Separator orientation="vertical" /><span>Changelog</span>
        </div>
      </div>
    </DemoBlock>

    <DemoBlock title="Alerts">
      <div class="grid w-full gap-3">
        <Alert><TerminalIcon /><AlertTitle>Heads up!</AlertTitle><AlertDescription>You can add components using the CLI.</AlertDescription></Alert>
        <Alert variant="destructive"><CircleAlertIcon /><AlertTitle>Payment failed</AlertTitle><AlertDescription>Your card was declined. Update your billing details.</AlertDescription></Alert>
        <Alert class="border-success/40 bg-success/5"><InfoIcon class="text-success" /><AlertTitle>Backup complete</AlertTitle><AlertDescription>All 1,284 records were saved.</AlertDescription></Alert>
      </div>
    </DemoBlock>

    <DemoBlock title="Empty states">
      <div class="grid w-full gap-4 md:grid-cols-2">
        <Empty class="border">
          <EmptyHeader>
            <EmptyMedia variant="icon"><InboxIcon /></EmptyMedia>
            <EmptyTitle>No projects yet</EmptyTitle>
            <EmptyDescription>Create your first project to get started.</EmptyDescription>
          </EmptyHeader>
          <EmptyContent><Button size="sm" @click="toast('Create project')"><PlusIcon /> New project</Button></EmptyContent>
        </Empty>
        <Empty class="border">
          <EmptyHeader>
            <EmptyMedia variant="icon"><SearchXIcon /></EmptyMedia>
            <EmptyTitle>No results for “{{ emptyQuery }}”</EmptyTitle>
            <EmptyDescription>Try a different search term.</EmptyDescription>
          </EmptyHeader>
          <EmptyContent><Button size="sm" variant="outline" @click="emptyQuery = ''">Clear search</Button></EmptyContent>
        </Empty>
      </div>
    </DemoBlock>

    <DemoBlock title="Tooltips" description="Hover or focus the buttons.">
      <Tooltip v-for="side in ['top', 'right', 'bottom', 'left'] as const" :key="side">
        <TooltipTrigger as-child><Button variant="outline" class="capitalize">{{ side }}</Button></TooltipTrigger>
        <TooltipContent :side="side">Tooltip on the {{ side }}</TooltipContent>
      </Tooltip>
    </DemoBlock>

    <DemoBlock title="Popovers">
      <Popover>
        <PopoverTrigger as-child><Button variant="outline">Open popover</Button></PopoverTrigger>
        <PopoverContent class="w-80">
          <div class="grid gap-4">
            <div class="space-y-1"><h4 class="leading-none font-medium">Dimensions</h4><p class="text-muted-foreground text-sm">Set the layer dimensions.</p></div>
            <div class="grid grid-cols-3 items-center gap-2"><Label for="pw">Width</Label><Input id="pw" v-model="popoverWidth" class="col-span-2 h-8" /></div>
            <div class="grid grid-cols-3 items-center gap-2"><Label for="ph">Height</Label><Input id="ph" v-model="popoverHeight" class="col-span-2 h-8" /></div>
          </div>
        </PopoverContent>
      </Popover>
      <span class="text-muted-foreground text-sm">{{ popoverWidth }} × {{ popoverHeight }}</span>
    </DemoBlock>

    <DemoBlock title="Accordions">
      <Accordion type="single" collapsible default-value="item-1" class="w-full max-w-lg">
        <AccordionItem value="item-1"><AccordionTrigger>Is it accessible?</AccordionTrigger><AccordionContent>Yes. It follows the WAI-ARIA accordion pattern.</AccordionContent></AccordionItem>
        <AccordionItem value="item-2"><AccordionTrigger>Does it work on Android?</AccordionTrigger><AccordionContent>The same component runs in the Android WebView with touch-sized targets.</AccordionContent></AccordionItem>
        <AccordionItem value="item-3"><AccordionTrigger>Can I theme it?</AccordionTrigger><AccordionContent>Every colour and radius comes from CSS design tokens.</AccordionContent></AccordionItem>
      </Accordion>
    </DemoBlock>

    <DemoBlock title="Collapsible panels">
      <Collapsible v-model:open="collapsibleOpen" class="w-full max-w-sm space-y-2">
        <div class="flex items-center justify-between">
          <h4 class="text-sm font-semibold">@uitemplate starred 3 repositories</h4>
          <CollapsibleTrigger as-child><Button variant="ghost" size="icon-sm" :aria-label="collapsibleOpen ? 'Collapse' : 'Expand'"><ChevronsUpDownIcon /></Button></CollapsibleTrigger>
        </div>
        <div class="rounded-md border px-4 py-2 font-mono text-sm">tauri-apps/tauri</div>
        <CollapsibleContent class="space-y-2">
          <div class="rounded-md border px-4 py-2 font-mono text-sm">vuejs/core</div>
          <div class="rounded-md border px-4 py-2 font-mono text-sm">unovis/unovis</div>
        </CollapsibleContent>
      </Collapsible>
    </DemoBlock>

    <DemoBlock title="Tabs">
      <Tabs default-value="account" class="w-full max-w-md">
        <TabsList class="grid w-full grid-cols-3">
          <TabsTrigger value="account">Account</TabsTrigger>
          <TabsTrigger value="password">Password</TabsTrigger>
          <TabsTrigger value="disabled" disabled>Disabled</TabsTrigger>
        </TabsList>
        <TabsContent value="account" class="space-y-2 pt-2"><Label for="tab-name">Name</Label><Input id="tab-name" default-value="Ada Lovelace" /></TabsContent>
        <TabsContent value="password" class="space-y-2 pt-2"><Label for="tab-pw">New password</Label><Input id="tab-pw" type="password" /></TabsContent>
      </Tabs>
    </DemoBlock>

    <DemoBlock title="Tables" description="Static table. See Data Tables for sorting, filtering and more.">
      <div class="w-full overflow-x-auto">
        <Table>
          <TableCaption>Recent invoices (demo data).</TableCaption>
          <TableHeader>
            <TableRow><TableHead>Invoice</TableHead><TableHead>Status</TableHead><TableHead>Method</TableHead><TableHead class="text-right">Amount</TableHead></TableRow>
          </TableHeader>
          <TableBody>
            <TableRow v-for="inv in invoices" :key="inv.id">
              <TableCell class="font-medium">{{ inv.id }}</TableCell><TableCell>{{ inv.status }}</TableCell><TableCell>{{ inv.method }}</TableCell>
              <TableCell class="text-right tabular-nums">{{ formatCurrency(inv.amount) }}</TableCell>
            </TableRow>
          </TableBody>
          <TableFooter><TableRow><TableCell :colspan="3">Total</TableCell><TableCell class="text-right tabular-nums">{{ formatCurrency(invoiceTotal) }}</TableCell></TableRow></TableFooter>
        </Table>
      </div>
    </DemoBlock>
  </div>
</template>
