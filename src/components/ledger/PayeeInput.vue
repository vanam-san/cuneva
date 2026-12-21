<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'
import { cn } from 'cn'

/**
 * A text field with the known payees listed under it as you type. The list is drawn by the app
 * (not the system's `<datalist>` popup), stays short and scrolls on its own, so on a phone the
 * field and the keyboard stay in view. Any new name can still be typed.
 */
defineOptions({ inheritAttrs: false })

const props = defineProps<{ modelValue: string; suggestions: readonly string[]; id?: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

/** Enough for typing; longer lists only make the page heavier. */
const LIMIT = 50

const listId = `${props.id ?? useId()}-list`
const open = ref(false)
const active = ref(-1)
const list = ref<HTMLUListElement | null>(null)
const input = ref<HTMLInputElement | null>(null)

const matches = computed(() => {
  const q = props.modelValue.trim().toLowerCase()
  if (!q) return props.suggestions.slice(0, LIMIT)
  const starts: string[] = []
  const contains: string[] = []
  for (const s of props.suggestions) {
    const i = s.toLowerCase().indexOf(q)
    if (i === 0) starts.push(s)
    else if (i > 0) contains.push(s)
  }
  const all = [...starts, ...contains]
  // The name typed in full is the only match: nothing left to suggest.
  if (all.length === 1 && all[0]!.toLowerCase() === q) return []
  return all.slice(0, LIMIT)
})

const shown = computed(() => open.value && matches.value.length > 0)

/** Splits a suggestion around the typed text, to show that part in bold. */
function parts(s: string): [string, string, string] {
  const q = props.modelValue.trim()
  const i = q ? s.toLowerCase().indexOf(q.toLowerCase()) : -1
  return i < 0 ? [s, '', ''] : [s.slice(0, i), s.slice(i, i + q.length), s.slice(i + q.length)]
}

function optionId(i: number) {
  return `${listId}-${i}`
}

/** The list's height: about five rows, less when the keyboard leaves less room. */
const MAX_LIST = 192
const MIN_LIST = 112
const GAP = 8
const listMax = ref(MAX_LIST)
/** Under the field, or above it when the keyboard leaves more room there. */
const above = ref(false)

/** The nearest ancestor that clips the list (the dialog), and whether it can scroll further. */
function clipParent(el: HTMLElement): HTMLElement | null {
  for (let e = el.parentElement; e; e = e.parentElement) {
    if (/(auto|scroll|hidden)/.test(getComputedStyle(e).overflowY)) return e
  }
  return null
}

/**
 * Keeps the field and the whole list above the on-screen keyboard. On Android the page keeps
 * its height when the keyboard opens; only the visual viewport shrinks, so the dialog runs on
 * behind the keyboard and `scrollIntoView` thinks the list is already visible. This measures
 * against the visual viewport and scrolls the dialog up as far as it can; if the list still
 * does not fit under the field, it opens above the field when there is more room there, and is
 * shortened to the room it has.
 */
function reveal() {
  void nextTick(() => {
    const l = list.value
    const field = input.value
    if (!l || !field || !shown.value) return
    const vv = window.visualViewport
    const bottom = vv ? vv.offsetTop + vv.height : window.innerHeight
    const clip = clipParent(l)
    const top = Math.max(vv ? vv.offsetTop : 0, clip ? clip.getBoundingClientRect().top : 0)
    const needed = Math.min(MAX_LIST, l.scrollHeight)
    const want = field.getBoundingClientRect().bottom + 4 + needed + GAP - bottom
    if (want > 0 && clip && clip.scrollHeight > clip.clientHeight) {
      const room = field.getBoundingClientRect().top - top - GAP
      clip.scrollTop += Math.max(0, Math.min(want, room))
    }
    const r = field.getBoundingClientRect()
    const below = bottom - r.bottom - 4 - GAP
    const over = r.top - top - 4 - GAP
    above.value = below < needed && over > below
    listMax.value = Math.max(MIN_LIST, Math.min(MAX_LIST, above.value ? over : below))
  })
}

function show() {
  open.value = true
  reveal()
}

function hide() {
  open.value = false
  active.value = -1
}

function type(value: string) {
  emit('update:modelValue', value)
  active.value = -1
  show()
}

function pick(s: string) {
  emit('update:modelValue', s)
  hide()
}

function move(step: number) {
  if (!shown.value) return show()
  const n = matches.value.length
  active.value = (active.value + step + n) % n
  void nextTick(() => document.getElementById(optionId(active.value))?.scrollIntoView?.({ block: 'nearest' }))
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    move(1)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    move(-1)
  } else if (e.key === 'Enter' && shown.value && active.value >= 0) {
    // Picks the suggestion instead of submitting the form.
    e.preventDefault()
    pick(matches.value[active.value]!)
  } else if (e.key === 'Escape' && shown.value) {
    // Closes the list without closing the dialog around it.
    e.preventDefault()
    e.stopPropagation()
    hide()
  }
}

// The keyboard opening or closing resizes the visible area: keep the list in view.
const viewport = typeof window !== 'undefined' ? window.visualViewport : null
watch(shown, (on) => {
  if (on) {
    viewport?.addEventListener('resize', reveal)
    reveal()
  } else viewport?.removeEventListener('resize', reveal)
})
onBeforeUnmount(() => viewport?.removeEventListener('resize', reveal))
</script>

<template>
  <div class="relative">
    <input
      v-bind="$attrs"
      :id="id"
      ref="input"
      :value="modelValue"
      type="text"
      role="combobox"
      autocomplete="off"
      aria-autocomplete="list"
      :aria-expanded="shown"
      :aria-controls="listId"
      :aria-activedescendant="shown && active >= 0 ? optionId(active) : undefined"
      data-slot="input"
      :class="cn(
        'placeholder:text-muted-foreground selection:bg-primary selection:text-primary-foreground dark:bg-input/30 border-input h-9 w-full min-w-0 rounded-md border bg-transparent px-3 py-1 text-base shadow-xs transition-[color,box-shadow] outline-none disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 md:text-sm',
        'focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-3',
      )"
      @input="type(($event.target as HTMLInputElement).value)"
      @focus="show"
      @click="show"
      @blur="hide"
      @keydown="onKeydown"
    >
    <ul
      v-show="shown"
      :id="listId"
      ref="list"
      role="listbox"
      aria-label="Known payees"
      :style="{ maxHeight: `${listMax}px` }"
      :data-side="above ? 'top' : 'bottom'"
      :class="above ? 'bottom-full mb-1' : 'top-full mt-1'"
      class="bg-popover text-popover-foreground absolute inset-x-0 z-50 overflow-y-auto overscroll-contain rounded-md border p-1 shadow-md [scrollbar-width:thin]"
    >
      <li
        v-for="(s, i) in matches"
        :id="optionId(i)"
        :key="s"
        role="option"
        :aria-selected="i === active"
        class="flex min-h-9 cursor-default items-center rounded-sm px-2 text-sm select-none"
        :class="i === active ? 'bg-accent text-accent-foreground' : 'hover:bg-accent/60'"
        @pointerdown.prevent
        @click="pick(s)"
      >
        <span class="truncate">{{ parts(s)[0] }}<span class="font-semibold">{{ parts(s)[1] }}</span>{{ parts(s)[2] }}</span>
      </li>
    </ul>
  </div>
</template>
