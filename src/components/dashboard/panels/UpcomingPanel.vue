<script setup lang="ts">
import PanelCard from '@/components/dashboard/PanelCard.vue'
import UpcomingList from '@/components/planning/UpcomingList.vue'

defineProps<{ title: string }>()
</script>

<template>
  <PanelCard :title="title" description="Scheduled items due in the next 14 days." to="/schedules" link="Schedules">
    <UpcomingList :days="14" :limit="6" />
  </PanelCard>
</template>
