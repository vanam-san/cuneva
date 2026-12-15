<script setup lang="ts">
import { useClipboard } from '@vueuse/core'
import { CheckIcon, CopyIcon, FileCodeIcon } from '@lucide/vue'
import { computed, ref } from 'vue'
import { toast } from 'vue-sonner'
import CodeEditor from '@/components/editors/CodeEditor.vue'
import RichTextEditor from '@/components/editors/RichTextEditor.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Button } from '@/components/ui/button'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Textarea } from '@/components/ui/textarea'
import { usePersistentState } from '@/composables/usePersistentState'
import { renderMarkdown } from '@/lib/markdown'
import { useAppearanceStore } from '@/stores/appearance'
import type { CodeLanguage } from '@/types/editors'

const appearance = useAppearanceStore()
const { copy, copied } = useClipboard({ legacy: true })

const SAMPLES: Record<CodeLanguage, string> = {
  typescript: `import { invoke } from '@tauri-apps/api/core'\n\ninterface AppInfo {\n  name: string\n  version: string\n}\n\nexport async function loadInfo(): Promise<AppInfo> {\n  return invoke<AppInfo>('app_info')\n}\n`,
  json: `{\n  "productName": "Tauri Vue UI Template",\n  "version": "1.0.0",\n  "identifier": "dev.uitemplate.tauri"\n}\n`,
  rust: `#[tauri::command]\npub fn greet(name: &str) -> String {\n    format!("Hello, {name}!")\n}\n`,
  markdown: `# Notes\n\n- Edit me\n- **Bold** and _italic_\n`,
}

const { state } = usePersistentState('editors', {
  version: 1,
  defaults: () => ({
    rich: '<h2>Welcome to the editor</h2><p>This is a <strong>Tiptap</strong> rich text editor. Try the toolbar, or use <code>Ctrl+B</code> and <code>Ctrl+I</code>.</p><ul><li>Lists</li><li>Quotes</li><li>Undo and redo</li></ul>',
    markdown: '# Markdown preview\n\nType on the left and the preview updates **live**.\n\n- Raw HTML is ignored\n- Output is sanitised with DOMPurify\n\n```ts\nconst answer = 42\n```\n\n> Links like https://tauri.app become clickable.\n',
    language: 'typescript' as CodeLanguage,
    code: SAMPLES.typescript,
  }),
})

const preview = computed(() => renderMarkdown(state.value.markdown))
const words = computed(() => state.value.markdown.trim().split(/\s+/).filter(Boolean).length)

function setLanguage(l: CodeLanguage) {
  state.value.language = l
  state.value.code = SAMPLES[l]
}

async function copyText(text: string, what: string) {
  await copy(text)
  toast.success(`${what} copied to clipboard`)
}

const tab = ref('rich')
</script>

<template>
  <div class="mx-auto w-full max-w-6xl space-y-4 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Editors" description="Rich text, Markdown with a live sanitised preview, and a syntax-highlighted code editor." :icon="FileCodeIcon" />

    <Tabs v-model="tab">
      <TabsList>
        <TabsTrigger value="rich">Rich text</TabsTrigger>
        <TabsTrigger value="markdown">Markdown</TabsTrigger>
        <TabsTrigger value="code">Code</TabsTrigger>
      </TabsList>

      <TabsContent value="rich" class="space-y-3 pt-2">
        <RichTextEditor v-model="state.rich" />
        <div class="flex justify-end">
          <Button variant="outline" size="sm" @click="copyText(state.rich, 'HTML')"><CheckIcon v-if="copied" /><CopyIcon v-else /> Copy HTML</Button>
        </div>
      </TabsContent>

      <TabsContent value="markdown" class="space-y-3 pt-2">
        <div class="grid gap-3 md:grid-cols-2">
          <Textarea v-model="state.markdown" class="min-h-80 font-mono text-sm" aria-label="Markdown source" spellcheck="false" />
          <!-- eslint-disable-next-line vue/no-v-html -- sanitised by renderMarkdown (DOMPurify) -->
          <div class="uitemplate-prose bg-card min-h-80 overflow-auto rounded-lg border p-4 focus-visible:ring-ring/50 outline-none focus-visible:ring-[3px]" tabindex="0" role="region" aria-label="Markdown preview" v-html="preview" />
        </div>
        <div class="flex items-center justify-between">
          <span class="text-muted-foreground text-xs">{{ words }} words</span>
          <Button variant="outline" size="sm" @click="copyText(state.markdown, 'Markdown')"><CopyIcon /> Copy Markdown</Button>
        </div>
      </TabsContent>

      <TabsContent value="code" class="space-y-3 pt-2">
        <div class="flex items-center justify-between gap-2">
          <Select :model-value="state.language" @update:model-value="(v) => setLanguage(v as CodeLanguage)">
            <SelectTrigger class="w-40" aria-label="Language"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem value="typescript">TypeScript</SelectItem>
              <SelectItem value="json">JSON</SelectItem>
              <SelectItem value="rust">Rust</SelectItem>
              <SelectItem value="markdown">Markdown</SelectItem>
            </SelectContent>
          </Select>
          <Button variant="outline" size="sm" @click="copyText(state.code, 'Code')"><CopyIcon /> Copy code</Button>
        </div>
        <CodeEditor v-if="tab === 'code'" v-model="state.code" :language="state.language" :dark="appearance.isDark" label="Code editor" />
      </TabsContent>
    </Tabs>
  </div>
</template>

<style>
/* Minimal typography for editor content and the Markdown preview. */
.uitemplate-prose { line-height: 1.65; font-size: 0.9375rem; }
.uitemplate-prose > * + * { margin-top: 0.75em; }
.uitemplate-prose h1 { font-size: 1.6em; font-weight: 700; line-height: 1.2; }
.uitemplate-prose h2 { font-size: 1.3em; font-weight: 650; line-height: 1.3; }
.uitemplate-prose h3 { font-size: 1.1em; font-weight: 600; }
.uitemplate-prose ul { list-style: disc; padding-left: 1.4em; }
.uitemplate-prose ol { list-style: decimal; padding-left: 1.4em; }
.uitemplate-prose blockquote { border-left: 3px solid var(--border); padding-left: 1em; color: var(--muted-foreground); }
.uitemplate-prose code { background: var(--muted); border-radius: 0.25rem; padding: 0.1em 0.35em; font-size: 0.875em; }
.uitemplate-prose pre { background: var(--muted); border-radius: 0.5rem; padding: 0.75em 1em; overflow-x: auto; }
.uitemplate-prose pre code { background: none; padding: 0; }
.uitemplate-prose a { color: var(--primary); text-decoration: underline; }
.uitemplate-prose p.is-editor-empty:first-child::before {
  content: attr(data-placeholder);
  color: var(--muted-foreground);
  float: left;
  height: 0;
  pointer-events: none;
}
</style>
