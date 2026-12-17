<script setup lang="ts">
import { DeleteIcon } from '@lucide/vue'
import { computed } from 'vue'
import { Button } from '@/components/ui/button'
import { padPress, padToMinor, type PadKey } from '@/lib/register'
import { formatMoney } from '@/stores/ledger'

/** A large calculator-style keypad for entering an amount quickly on a phone. */
const props = defineProps<{ modelValue: string; decimals: number; currency: string; sign: 'out' | 'in' }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const KEYS: PadKey[] = ['1', '2', '3', '4', '5', '6', '7', '8', '9']

const display = computed(() => {
  try {
    return formatMoney(padToMinor(props.modelValue, props.decimals), props.currency, props.decimals)
  } catch {
    return props.modelValue
  }
})

function press(key: PadKey) {
  emit('update:modelValue', padPress(props.modelValue, key, props.decimals))
}

function onKey(e: KeyboardEvent) {
  const map: Record<string, PadKey> = { Backspace: 'back', Delete: 'clear', Escape: 'clear', '.': '.', ',': '.' }
  const key = /^\d$/.test(e.key) ? (e.key as PadKey) : map[e.key]
  if (!key || (key === 'clear' && !props.modelValue)) return
  e.preventDefault()
  e.stopPropagation()
  press(key)
}
</script>

<template>
  <div class="space-y-3" tabindex="0" aria-label="Amount keypad. Type digits or use the keys." @keydown="onKey">
    <output
      class="block truncate rounded-lg border px-4 py-3 text-right text-3xl font-semibold tabular-nums"
      :class="sign === 'out' ? 'text-foreground' : 'text-emerald-600 dark:text-emerald-400'"
      aria-live="polite"
      data-testid="pad-display"
    >
      {{ sign === 'out' ? '−' : '+' }}{{ display }}
    </output>
    <div class="grid grid-cols-3 gap-2">
      <Button
        v-for="k in KEYS"
        :key="k"
        type="button"
        variant="secondary"
        class="h-14 text-xl font-medium"
        :aria-label="k"
        @click="press(k)"
      >
        {{ k }}
      </Button>
      <Button
        type="button"
        variant="secondary"
        class="h-14 text-xl"
        :disabled="decimals === 0"
        aria-label="Decimal point"
        @click="press('.')"
      >
        .
      </Button>
      <Button type="button" variant="secondary" class="h-14 text-xl font-medium" aria-label="0" @click="press('0')">0</Button>
      <Button type="button" variant="secondary" class="h-14" aria-label="Delete last digit" @click="press('back')" @dblclick="press('clear')">
        <DeleteIcon class="size-6" aria-hidden="true" />
      </Button>
    </div>
  </div>
</template>
