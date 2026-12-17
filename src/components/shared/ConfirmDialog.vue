<script setup lang="ts">
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { buttonVariants } from '@/components/ui/button'
import { confirmState, settleConfirm } from '@/composables/useConfirm'

/**
 * The action and cancel buttons close the dialog in their own click handler, which runs before
 * ours: settling "no" right away would answer every confirmation with "no". Escape and a click
 * outside close it too. So a close settles "no" only after the click has had its turn.
 */
function onOpenChange(open: boolean) {
  if (!open) queueMicrotask(() => settleConfirm(false))
}
</script>

<template>
  <AlertDialog :open="confirmState.open" @update:open="onOpenChange">
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle>{{ confirmState.title }}</AlertDialogTitle>
        <AlertDialogDescription v-if="confirmState.description">{{ confirmState.description }}</AlertDialogDescription>
      </AlertDialogHeader>
      <AlertDialogFooter>
        <AlertDialogCancel @click="settleConfirm(false)">{{ confirmState.cancelLabel }}</AlertDialogCancel>
        <AlertDialogAction :class="confirmState.destructive ? buttonVariants({ variant: 'destructive' }) : ''" @click="settleConfirm(true)">
          {{ confirmState.confirmLabel }}
        </AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  </AlertDialog>
</template>
