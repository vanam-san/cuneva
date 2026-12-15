<script setup lang="ts">
import { javascript } from '@codemirror/lang-javascript'
import { json } from '@codemirror/lang-json'
import { markdown } from '@codemirror/lang-markdown'
import { rust } from '@codemirror/lang-rust'
import { Compartment, EditorState } from '@codemirror/state'
import { oneDark } from '@codemirror/theme-one-dark'
import { basicSetup, EditorView } from 'codemirror'
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { CodeLanguage } from '@/types/editors'

const props = defineProps<{ language: CodeLanguage; dark: boolean; label?: string }>()
const model = defineModel<string>({ default: '' })
const host = ref<HTMLElement>()
let view: EditorView | undefined
const lang = new Compartment()
const theme = new Compartment()

const languageExt = (l: CodeLanguage) => ({ typescript: javascript({ typescript: true }), json: json(), rust: rust(), markdown: markdown() })[l]
const themeExt = (dark: boolean) => (dark ? oneDark : [])

onMounted(() => {
  view = new EditorView({
    parent: host.value!,
    state: EditorState.create({
      doc: model.value,
      extensions: [
        basicSetup,
        lang.of(languageExt(props.language)),
        theme.of(themeExt(props.dark)),
        EditorView.contentAttributes.of({ 'aria-label': props.label ?? 'Code editor' }),
        EditorView.updateListener.of((u) => u.docChanged && (model.value = u.state.doc.toString())),
        EditorView.theme({ '&': { fontSize: '13px', height: '100%' }, '.cm-scroller': { fontFamily: 'var(--font-mono, ui-monospace, monospace)' } }),
      ],
    }),
  })
})
watch(() => props.language, (l) => view?.dispatch({ effects: lang.reconfigure(languageExt(l)) }))
watch(() => props.dark, (d) => view?.dispatch({ effects: theme.reconfigure(themeExt(d)) }))
watch(model, (v) => {
  if (view && v !== view.state.doc.toString()) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: v } })
})
onBeforeUnmount(() => view?.destroy())
</script>

<template>
  <div ref="host" class="h-80 overflow-hidden rounded-lg border [&_.cm-editor]:h-full" />
</template>
