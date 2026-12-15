<script setup lang="ts">
import { CopyIcon, LogOutIcon, MailIcon, MessageSquareIcon, MinusIcon, PlusIcon, ScissorsIcon, SettingsIcon, Trash2Icon, UserIcon } from '@lucide/vue'
import { ref } from 'vue'
import { toast } from 'vue-sonner'
import DemoBlock from '@/components/showcase/DemoBlock.vue'
import ShowcaseToc from '@/components/showcase/ShowcaseToc.vue'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog'
import { Button, buttonVariants } from '@/components/ui/button'
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList, CommandSeparator, CommandShortcut } from '@/components/ui/command'
import {
  ContextMenu,
  ContextMenuCheckboxItem,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuRadioGroup,
  ContextMenuRadioItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog'
import { Drawer, DrawerClose, DrawerContent, DrawerDescription, DrawerFooter, DrawerHeader, DrawerTitle, DrawerTrigger } from '@/components/ui/drawer'
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useConfirm } from '@/composables/useConfirm'
import { useUiStore } from '@/stores/ui'

const ui = useUiStore()
const confirm = useConfirm()

const profileName = ref('Avery Chen')
const dialogOpen = ref(false)
function saveProfile() {
  dialogOpen.value = false
  toast.success(`Saved name “${profileName.value}”`)
}

const goal = ref(350)
const showStatus = ref(true)
const showPanel = ref(false)
const position = ref('bottom')
const ctxBookmarks = ref(true)
const ctxPerson = ref('pedro')
const items = ref(['Quarterly report.pdf', 'Design review.fig', 'Budget 2026.xlsx'])

async function deleteItem(name: string) {
  const ok = await confirm({ title: `Delete “${name}”?`, description: 'This removes the item from the demo list.', confirmLabel: 'Delete', destructive: true, respectSkipSetting: true })
  if (ok) {
    items.value = items.value.filter((i) => i !== name)
    toast.success(`Deleted ${name}`, { action: { label: 'Undo', onClick: () => items.value.push(name) } })
  }
}

function promiseToast() {
  toast.promise(new Promise((resolve, reject) => setTimeout(() => (Math.random() > 0.3 ? resolve('ok') : reject(new Error('timeout'))), 1500)), {
    loading: 'Publishing (simulated)…',
    success: 'Published!',
    error: 'Publishing failed (simulated, ~30% chance)',
  })
}
</script>

<template>
  <div class="space-y-6">
    <ShowcaseToc :items="['Dialogs', 'Alert dialogs', 'Drawers', 'Dropdown menus', 'Context menus', 'Command palette', 'Toast notifications', 'Confirmation dialogs']" />

    <DemoBlock title="Dialogs">
      <Dialog v-model:open="dialogOpen">
        <DialogTrigger as-child><Button variant="outline">Edit profile</Button></DialogTrigger>
        <DialogContent class="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Edit profile</DialogTitle>
            <DialogDescription>Make changes to your profile. Click save when you're done.</DialogDescription>
          </DialogHeader>
          <form class="space-y-2" @submit.prevent="saveProfile">
            <Label for="dlg-name">Name</Label>
            <Input id="dlg-name" v-model="profileName" required />
            <DialogFooter class="pt-3">
              <DialogClose as-child><Button type="button" variant="outline">Cancel</Button></DialogClose>
              <Button type="submit" :disabled="!profileName.trim()">Save changes</Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </DemoBlock>

    <DemoBlock title="Alert dialogs" description="Interrupts the user and requires an explicit choice.">
      <AlertDialog>
        <AlertDialogTrigger as-child><Button variant="destructive">Delete account</Button></AlertDialogTrigger>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Are you absolutely sure?</AlertDialogTitle>
            <AlertDialogDescription>This cannot be undone. (Demo — nothing is deleted.)</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction :class="buttonVariants({ variant: 'destructive' })" @click="toast('Account deletion simulated')">Delete</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </DemoBlock>

    <DemoBlock title="Drawers" description="Bottom drawer with swipe-to-dismiss on touch devices.">
      <Drawer>
        <DrawerTrigger as-child><Button variant="outline">Open drawer</Button></DrawerTrigger>
        <DrawerContent>
          <div class="mx-auto w-full max-w-sm">
            <DrawerHeader>
              <DrawerTitle>Move goal</DrawerTitle>
              <DrawerDescription>Set your daily activity goal.</DrawerDescription>
            </DrawerHeader>
            <div class="flex items-center justify-center gap-6 p-4">
              <Button variant="outline" size="icon" class="rounded-full" aria-label="Decrease" :disabled="goal <= 200" @click="goal -= 10"><MinusIcon /></Button>
              <div class="text-center"><p class="text-6xl font-bold tabular-nums">{{ goal }}</p><p class="text-muted-foreground text-xs uppercase">calories/day</p></div>
              <Button variant="outline" size="icon" class="rounded-full" aria-label="Increase" :disabled="goal >= 600" @click="goal += 10"><PlusIcon /></Button>
            </div>
            <DrawerFooter>
              <DrawerClose as-child><Button @click="toast.success(`Goal set to ${goal}`)">Submit</Button></DrawerClose>
              <DrawerClose as-child><Button variant="outline">Cancel</Button></DrawerClose>
            </DrawerFooter>
          </div>
        </DrawerContent>
      </Drawer>
    </DemoBlock>

    <DemoBlock title="Dropdown menus" description="Groups, shortcuts, submenus, checkbox and radio items.">
      <DropdownMenu>
        <DropdownMenuTrigger as-child><Button variant="outline">Open menu</Button></DropdownMenuTrigger>
        <DropdownMenuContent class="w-56" align="start">
          <DropdownMenuLabel>My account</DropdownMenuLabel>
          <DropdownMenuGroup>
            <DropdownMenuItem @select="toast('Profile')"><UserIcon /> Profile <DropdownMenuShortcut>⇧⌘P</DropdownMenuShortcut></DropdownMenuItem>
            <DropdownMenuItem @select="toast('Settings')"><SettingsIcon /> Settings <DropdownMenuShortcut>⌘,</DropdownMenuShortcut></DropdownMenuItem>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger><MailIcon /> Invite users</DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                <DropdownMenuItem @select="toast('Invite by email')"><MailIcon /> Email</DropdownMenuItem>
                <DropdownMenuItem @select="toast('Invite by message')"><MessageSquareIcon /> Message</DropdownMenuItem>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuLabel>View</DropdownMenuLabel>
          <DropdownMenuCheckboxItem v-model="showStatus">Status bar</DropdownMenuCheckboxItem>
          <DropdownMenuCheckboxItem v-model="showPanel">Activity panel</DropdownMenuCheckboxItem>
          <DropdownMenuSeparator />
          <DropdownMenuLabel>Panel position</DropdownMenuLabel>
          <DropdownMenuRadioGroup v-model="position">
            <DropdownMenuRadioItem value="top">Top</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="bottom">Bottom</DropdownMenuRadioItem>
            <DropdownMenuRadioItem value="right">Right</DropdownMenuRadioItem>
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuItem variant="destructive" @select="toast('Signed out (demo)')"><LogOutIcon /> Log out</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <span class="text-muted-foreground text-sm">Status bar: {{ showStatus ? 'on' : 'off' }} · Panel: {{ showPanel ? 'on' : 'off' }} · {{ position }}</span>
    </DemoBlock>

    <DemoBlock title="Context menus" description="Right-click (or long-press on touch) inside the area.">
      <ContextMenu>
        <ContextMenuTrigger class="text-muted-foreground flex h-36 w-full max-w-sm items-center justify-center rounded-lg border border-dashed text-sm">
          Right-click here
        </ContextMenuTrigger>
        <ContextMenuContent class="w-56">
          <ContextMenuItem @select="toast('Cut')"><ScissorsIcon /> Cut <ContextMenuShortcut>Ctrl X</ContextMenuShortcut></ContextMenuItem>
          <ContextMenuItem @select="toast('Copied')"><CopyIcon /> Copy <ContextMenuShortcut>Ctrl C</ContextMenuShortcut></ContextMenuItem>
          <ContextMenuSub>
            <ContextMenuSubTrigger>More tools</ContextMenuSubTrigger>
            <ContextMenuSubContent class="w-44">
              <ContextMenuItem @select="toast('Saved page')">Save page as…</ContextMenuItem>
              <ContextMenuItem @select="toast('Developer tools are not available in the demo')">Developer tools</ContextMenuItem>
            </ContextMenuSubContent>
          </ContextMenuSub>
          <ContextMenuSeparator />
          <ContextMenuCheckboxItem v-model="ctxBookmarks">Show bookmarks</ContextMenuCheckboxItem>
          <ContextMenuSeparator />
          <ContextMenuLabel>People</ContextMenuLabel>
          <ContextMenuRadioGroup v-model="ctxPerson">
            <ContextMenuRadioItem value="pedro">Pedro Duarte</ContextMenuRadioItem>
            <ContextMenuRadioItem value="colm">Colm Tuite</ContextMenuRadioItem>
          </ContextMenuRadioGroup>
        </ContextMenuContent>
      </ContextMenu>
    </DemoBlock>

    <DemoBlock title="Command palette" description="Inline command menu; the global palette opens with Ctrl+K.">
      <div class="w-full max-w-md space-y-3">
        <Command class="rounded-lg border shadow-sm">
          <CommandInput placeholder="Type a command or search…" />
          <CommandList aria-label="Commands">
            <CommandEmpty>No results found.</CommandEmpty>
            <CommandGroup heading="Suggestions">
              <CommandItem value="calendar" @select="toast('Calendar')">Calendar</CommandItem>
              <CommandItem value="search emoji" @select="toast('Search emoji')">Search emoji</CommandItem>
            </CommandGroup>
            <CommandSeparator decorative />
            <CommandGroup heading="Settings">
              <CommandItem value="profile" @select="toast('Profile')"><UserIcon /> Profile <CommandShortcut>⌘P</CommandShortcut></CommandItem>
              <CommandItem value="mail" @select="toast('Mail')"><MailIcon /> Mail <CommandShortcut>⌘B</CommandShortcut></CommandItem>
            </CommandGroup>
          </CommandList>
        </Command>
        <Button variant="outline" @click="ui.commandPaletteOpen = true">Open global palette</Button>
      </div>
    </DemoBlock>

    <DemoBlock title="Toast notifications">
      <Button variant="outline" @click="toast('Event created', { description: 'Sunday, December 3 at 9:00 AM' })">Default</Button>
      <Button variant="outline" @click="toast.success('Changes saved')">Success</Button>
      <Button variant="outline" @click="toast.info('New version available')">Info</Button>
      <Button variant="outline" @click="toast.warning('Storage almost full')">Warning</Button>
      <Button variant="outline" @click="toast.error('Could not connect')">Error</Button>
      <Button variant="outline" @click="toast('Message archived', { action: { label: 'Undo', onClick: () => toast('Restored') } })">With action</Button>
      <Button variant="outline" @click="promiseToast">Promise</Button>
    </DemoBlock>

    <DemoBlock title="Confirmation dialogs" description="Promise-based useConfirm() helper, honouring Settings → General.">
      <ul class="w-full max-w-sm divide-y rounded-lg border">
        <li v-for="item in items" :key="item" class="flex items-center justify-between px-3 py-2 text-sm">
          {{ item }}
          <Button variant="ghost" size="icon-sm" :aria-label="`Delete ${item}`" @click="deleteItem(item)"><Trash2Icon /></Button>
        </li>
        <li v-if="!items.length" class="text-muted-foreground px-3 py-4 text-center text-sm">
          All items deleted.
          <Button variant="link" size="sm" @click="items = ['Quarterly report.pdf', 'Design review.fig', 'Budget 2026.xlsx']">Restore</Button>
        </li>
      </ul>
    </DemoBlock>
  </div>
</template>
