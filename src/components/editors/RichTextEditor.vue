<script setup lang="ts">
import Placeholder from '@tiptap/extension-placeholder'
import StarterKit from '@tiptap/starter-kit'
import { EditorContent, useEditor } from '@tiptap/vue-3'
import { BoldIcon, CodeIcon, Heading2Icon, ItalicIcon, ListIcon, ListOrderedIcon, QuoteIcon, Redo2Icon, StrikethroughIcon, Undo2Icon } from '@lucide/vue'
import { onBeforeUnmount, watch } from 'vue'
import { Button } from '@/components/ui/button'
import { Separator } from '@/components/ui/separator'

const model = defineModel<string>({ default: '' })

const editor = useEditor({
  content: model.value,
  extensions: [StarterKit, Placeholder.configure({ placeholder: 'Start writing…' })],
  editorProps: { attributes: { class: 'uitemplate-prose min-h-64 p-4 outline-none', 'aria-label': 'Rich text editor' } },
  onUpdate: ({ editor }) => (model.value = editor.getHTML()),
})
watch(model, (html) => {
  if (editor.value && html !== editor.value.getHTML()) editor.value.commands.setContent(html, { emitUpdate: false })
})
onBeforeUnmount(() => editor.value?.destroy())

type Cmd = { label: string; icon: unknown; run: () => void; active?: () => boolean }
const chain = () => editor.value!.chain().focus()
const commands: Cmd[] = [
  { label: 'Bold', icon: BoldIcon, run: () => chain().toggleBold().run(), active: () => !!editor.value?.isActive('bold') },
  { label: 'Italic', icon: ItalicIcon, run: () => chain().toggleItalic().run(), active: () => !!editor.value?.isActive('italic') },
  { label: 'Strikethrough', icon: StrikethroughIcon, run: () => chain().toggleStrike().run(), active: () => !!editor.value?.isActive('strike') },
  { label: 'Inline code', icon: CodeIcon, run: () => chain().toggleCode().run(), active: () => !!editor.value?.isActive('code') },
  { label: 'Heading', icon: Heading2Icon, run: () => chain().toggleHeading({ level: 2 }).run(), active: () => !!editor.value?.isActive('heading', { level: 2 }) },
  { label: 'Bullet list', icon: ListIcon, run: () => chain().toggleBulletList().run(), active: () => !!editor.value?.isActive('bulletList') },
  { label: 'Numbered list', icon: ListOrderedIcon, run: () => chain().toggleOrderedList().run(), active: () => !!editor.value?.isActive('orderedList') },
  { label: 'Quote', icon: QuoteIcon, run: () => chain().toggleBlockquote().run(), active: () => !!editor.value?.isActive('blockquote') },
]
</script>

<template>
  <div class="rounded-lg border">
    <div v-if="editor" class="flex flex-wrap items-center gap-0.5 border-b p-1" role="toolbar" aria-label="Formatting">
      <Button
        v-for="c in commands"
        :key="c.label"
        variant="ghost"
        size="icon-sm"
        :aria-label="c.label"
        :aria-pressed="c.active?.()"
        :class="{ 'bg-accent text-accent-foreground': c.active?.() }"
        @click="c.run"
      >
        <component :is="c.icon" />
      </Button>
      <Separator orientation="vertical" class="mx-1 h-5" />
      <Button variant="ghost" size="icon-sm" aria-label="Undo" :disabled="!editor.can().undo()" @click="chain().undo().run()"><Undo2Icon /></Button>
      <Button variant="ghost" size="icon-sm" aria-label="Redo" :disabled="!editor.can().redo()" @click="chain().redo().run()"><Redo2Icon /></Button>
    </div>
    <EditorContent :editor="editor" />
  </div>
</template>
