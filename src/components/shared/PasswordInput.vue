<script setup lang="ts">
import { EyeIcon, EyeOffIcon } from '@lucide/vue'
import { ref } from 'vue'
import { Input } from '@/components/ui/input'

/** A password field with a show/hide button. Extra attributes go to the <input>. */
defineOptions({ inheritAttrs: false })

const model = defineModel<string>({ required: true })
withDefaults(defineProps<{ autocomplete?: 'current-password' | 'new-password' }>(), { autocomplete: 'current-password' })

const visible = ref(false)
</script>

<template>
  <div class="relative">
    <Input
      v-bind="$attrs"
      v-model="model"
      :type="visible ? 'text' : 'password'"
      :autocomplete="autocomplete"
      autocapitalize="off"
      autocorrect="off"
      spellcheck="false"
      class="h-11 pr-11"
    />
    <button
      type="button"
      class="text-muted-foreground hover:text-foreground focus-visible:ring-ring/50 absolute inset-y-0 right-0 flex w-11 items-center justify-center rounded-r-md outline-none focus-visible:ring-3"
      :aria-label="visible ? 'Hide password' : 'Show password'"
      :aria-pressed="visible"
      @click="visible = !visible"
    >
      <EyeOffIcon v-if="visible" class="size-4" aria-hidden="true" />
      <EyeIcon v-else class="size-4" aria-hidden="true" />
    </button>
  </div>
</template>
