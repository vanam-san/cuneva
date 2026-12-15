<script setup lang="ts">
import { ArrowRightIcon, CheckIcon } from '@lucide/vue'
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import PageHeader from '@/components/shared/PageHeader.vue'
import PhaseNotice from '@/components/shared/PhaseNotice.vue'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { childPath } from '@/config/navigation'
import { useActiveSection } from '@/composables/useActiveSection'

const { section, slug } = useActiveSection()
const child = computed(() => (slug.value ? section.value?.children?.find((c) => c.slug === slug.value) : undefined))
</script>

<template>
  <div v-if="section" class="mx-auto w-full max-w-6xl space-y-6 p-4 sm:p-6 lg:p-8">
    <PageHeader
      :title="child ? `${child.title}${section.id === 'charts' ? ' chart' : ''}` : section.title"
      :description="section.description"
      :icon="section.icon"
    />
    <PhaseNotice :phase="section.phase" :feature="child ? `${section.title} › ${child.title}` : section.title" />

    <Card>
      <CardHeader>
        <CardTitle class="text-base">Planned capabilities</CardTitle>
        <CardDescription>Scope from the project sheet for this section.</CardDescription>
      </CardHeader>
      <CardContent>
        <ul class="grid gap-2 sm:grid-cols-2">
          <li v-for="feature in section.features" :key="feature" class="flex items-start gap-2 text-sm">
            <CheckIcon class="text-primary mt-0.5 size-4 shrink-0" />
            {{ feature }}
          </li>
        </ul>
      </CardContent>
    </Card>

    <section v-if="section.children?.length && !child" aria-labelledby="pages-heading" class="space-y-3">
      <h2 id="pages-heading" class="text-sm font-medium">Pages in this section</h2>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <RouterLink
          v-for="c in section.children"
          :key="c.slug"
          :to="childPath(section, c.slug)"
          class="group bg-card hover:border-primary/40 hover:bg-accent/40 focus-visible:ring-ring/50 flex items-center justify-between rounded-lg border px-4 py-3 text-sm transition-colors outline-none focus-visible:ring-[3px]"
        >
          {{ c.title }}
          <ArrowRightIcon class="text-muted-foreground size-4 transition-transform group-hover:translate-x-0.5" />
        </RouterLink>
      </div>
    </section>
  </div>
</template>
