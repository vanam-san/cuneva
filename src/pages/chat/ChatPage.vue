<script setup lang="ts">
import { ArrowLeftIcon, MessagesSquareIcon, PaperclipIcon, SendIcon, XIcon } from '@lucide/vue'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import SearchInput from '@/components/forms/SearchInput.vue'
import DemoBadge from '@/components/shared/DemoBadge.vue'
import { Avatar, AvatarFallback } from '@/components/ui/avatar'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from '@/components/ui/empty'
import { Textarea } from '@/components/ui/textarea'
import { usePersistentState } from '@/composables/usePersistentState'
import { AUTO_REPLIES, type ChatAttachment, type Conversation, demoConversations, isConversationList, searchConversations } from '@/data/chat'
import { formatBytes, formatDate } from '@/lib/format'
import { formatRelativeTime } from '@/utils/time'

const { state: conversations } = usePersistentState<Conversation[]>('chat', {
  version: 1,
  defaults: () => demoConversations(),
  validate: (raw) => (isConversationList(raw) ? raw : null),
})

const query = ref('')
const activeId = ref<string | null>(null)
const lastAt = (c: Conversation) => c.messages.at(-1)?.at ?? ''
const filtered = computed(() => [...searchConversations(conversations.value, query.value)].sort((a, b) => lastAt(b).localeCompare(lastAt(a))))
const active = computed(() => conversations.value.find((c) => c.id === activeId.value))
const lastMessage = (c: Conversation) => c.messages.at(-1)

const draft = ref('')
const attachments = ref<ChatAttachment[]>([])
const typing = ref(false)
const scroller = ref<HTMLElement>()
const fileInput = ref<HTMLInputElement>()
let replyTimer: ReturnType<typeof setTimeout> | undefined
onBeforeUnmount(() => clearTimeout(replyTimer))

function open(id: string) {
  activeId.value = id
  const c = conversations.value.find((x) => x.id === id)
  if (c) c.unread = 0
}

async function scrollToEnd() {
  await nextTick()
  scroller.value?.scrollTo({ top: scroller.value.scrollHeight })
}
watch(activeId, scrollToEnd)

function send() {
  const c = active.value
  const text = draft.value.trim()
  if (!c || (!text && !attachments.value.length)) return
  c.messages.push({ id: `m${Date.now()}`, from: 'me', text, at: new Date().toISOString(), attachments: attachments.value.length ? attachments.value : undefined })
  draft.value = ''
  attachments.value = []
  scrollToEnd()
  // Simulated reply so the conversation feels alive; nothing leaves the device.
  typing.value = true
  clearTimeout(replyTimer)
  replyTimer = setTimeout(() => {
    typing.value = false
    c.messages.push({ id: `m${Date.now()}`, from: 'them', text: AUTO_REPLIES[c.messages.length % AUTO_REPLIES.length]!, at: new Date().toISOString() })
    scrollToEnd()
  }, 1200)
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
    e.preventDefault()
    send()
  }
}

function attach(files: FileList | null) {
  if (!files) return
  attachments.value = [...attachments.value, ...Array.from(files).slice(0, 5).map((f) => ({ name: f.name, size: f.size }))]
}
</script>

<template>
  <div class="flex h-[calc(100dvh-8rem)] min-h-[28rem] w-full gap-0 p-0 lg:h-[calc(100dvh-3.5rem)] lg:p-6">
    <div class="bg-card flex w-full overflow-hidden lg:rounded-xl lg:border">
      <!-- Conversation list -->
      <aside class="flex w-full flex-col border-r lg:w-80 lg:shrink-0" :class="active ? 'hidden lg:flex' : 'flex'" aria-label="Conversations">
        <div class="space-y-3 border-b p-3">
          <div class="flex items-center justify-between">
            <h1 class="flex items-center gap-2 font-semibold"><MessagesSquareIcon class="size-5" /> Chat</h1>
            <DemoBadge />
          </div>
          <SearchInput v-model="query" placeholder="Search messages…" aria-label="Search conversations" />
        </div>
        <ul class="flex-1 overflow-y-auto">
          <li v-for="c in filtered" :key="c.id">
            <button
              type="button"
              class="hover:bg-muted/60 flex w-full items-center gap-3 px-3 py-3 text-left"
              :class="{ 'bg-muted': c.id === activeId }"
              :aria-current="c.id === activeId ? 'true' : undefined"
              @click="open(c.id)"
            >
              <span class="relative">
                <Avatar><AvatarFallback>{{ c.initials }}</AvatarFallback></Avatar>
                <span v-if="c.online" class="bg-success ring-card absolute right-0 bottom-0 size-2.5 rounded-full ring-2" aria-label="Online" />
              </span>
              <span class="min-w-0 flex-1">
                <span class="flex items-center justify-between gap-2">
                  <span class="truncate text-sm font-medium">{{ c.name }}</span>
                  <span v-if="lastMessage(c)" class="text-muted-foreground shrink-0 text-xs">{{ formatRelativeTime(lastMessage(c)!.at) }}</span>
                </span>
                <span class="flex items-center justify-between gap-2">
                  <span class="text-muted-foreground truncate text-xs">{{ lastMessage(c)?.text || 'No messages yet' }}</span>
                  <Badge v-if="c.unread" class="h-5 min-w-5 rounded-full px-1 tabular-nums">{{ c.unread }}</Badge>
                </span>
              </span>
            </button>
          </li>
          <li v-if="!filtered.length" class="text-muted-foreground p-6 text-center text-sm">No conversations match “{{ query }}”.</li>
        </ul>
      </aside>

      <!-- Thread -->
      <section v-if="active" class="flex min-w-0 flex-1 flex-col" :aria-label="`Conversation with ${active.name}`">
        <header class="flex items-center gap-3 border-b px-3 py-2.5">
          <Button variant="ghost" size="icon" class="lg:hidden" aria-label="Back to conversations" @click="activeId = null"><ArrowLeftIcon /></Button>
          <Avatar class="size-8"><AvatarFallback class="text-xs">{{ active.initials }}</AvatarFallback></Avatar>
          <div>
            <p class="text-sm font-medium">{{ active.name }}</p>
            <p class="text-muted-foreground text-xs">{{ typing ? 'typing…' : active.online ? 'Online' : 'Offline' }}</p>
          </div>
        </header>
        <div ref="scroller" class="flex-1 space-y-2 overflow-y-auto p-4" role="log" aria-live="polite">
          <p v-if="!active.messages.length" class="text-muted-foreground py-10 text-center text-sm">Say hello to {{ active.name.split(' ')[0] }} 👋</p>
          <div v-for="m in active.messages" :key="m.id" class="flex" :class="m.from === 'me' ? 'justify-end' : 'justify-start'">
            <div class="max-w-[80%] rounded-2xl px-3 py-2 text-sm" :class="m.from === 'me' ? 'bg-primary text-primary-foreground rounded-br-sm' : 'bg-muted rounded-bl-sm'">
              <p v-if="m.text" class="break-words whitespace-pre-wrap">{{ m.text }}</p>
              <ul v-if="m.attachments" class="mt-1 space-y-1">
                <li v-for="a in m.attachments" :key="a.name" class="flex items-center gap-1.5 rounded bg-black/10 px-2 py-1 text-xs">
                  <PaperclipIcon class="size-3" />{{ a.name }} · {{ formatBytes(a.size) }}
                </li>
              </ul>
              <p class="mt-0.5 text-right text-[10px] opacity-70">{{ formatDate(m.at, { timeStyle: 'short' }) }}</p>
            </div>
          </div>
        </div>
        <form class="space-y-2 border-t p-3" @submit.prevent="send">
          <ul v-if="attachments.length" class="flex flex-wrap gap-1.5" aria-label="Attachments">
            <li v-for="(a, i) in attachments" :key="i">
              <Badge variant="secondary" class="gap-1">
                {{ a.name }}
                <button type="button" :aria-label="`Remove ${a.name}`" @click="attachments.splice(i, 1)"><XIcon class="size-3" /></button>
              </Badge>
            </li>
          </ul>
          <div class="flex items-end gap-2">
            <Button type="button" variant="ghost" size="icon" aria-label="Attach files" @click="fileInput?.click()"><PaperclipIcon /></Button>
            <input ref="fileInput" type="file" multiple class="hidden" aria-label="Attach files" @change="attach(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''" />
            <Textarea v-model="draft" rows="1" class="max-h-32 min-h-9 resize-none" placeholder="Write a message…" aria-label="Message" @keydown="onKeydown" />
            <Button type="submit" size="icon" aria-label="Send" :disabled="!draft.trim() && !attachments.length"><SendIcon /></Button>
          </div>
          <p class="text-muted-foreground hidden text-xs lg:block">Enter to send · Shift+Enter for a new line · attachments are not uploaded</p>
        </form>
      </section>

      <Empty v-else class="hidden flex-1 lg:flex">
        <EmptyHeader>
          <EmptyMedia variant="icon"><MessagesSquareIcon /></EmptyMedia>
          <EmptyTitle>No conversation selected</EmptyTitle>
          <EmptyDescription>Pick a conversation from the list to start chatting.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    </div>
  </div>
</template>
