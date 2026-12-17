<script setup lang="ts">
import { ArrowLeftRightIcon, InfoIcon } from '@lucide/vue'
import TransactionRegister from '@/components/ledger/TransactionRegister.vue'
import PageHeader from '@/components/shared/PageHeader.vue'
import { Alert, AlertDescription } from '@/components/ui/alert'
import { ledgerBackend, PREVIEW_NOTICE } from '@/services/ledger'

const preview = ledgerBackend().kind === 'preview'
</script>

<template>
  <div class="mx-auto w-full max-w-5xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader title="Transactions" description="Every expense, income and transfer." :icon="ArrowLeftRightIcon" />
    <Alert v-if="preview">
      <InfoIcon aria-hidden="true" />
      <AlertDescription>{{ PREVIEW_NOTICE }}</AlertDescription>
    </Alert>
    <TransactionRegister />
  </div>
</template>
