<script setup lang="ts">
import { RouterLink } from 'vue-router'
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from '@/components/ui/breadcrumb'
import { useBreadcrumbs } from '@/composables/useBreadcrumbs'

const crumbs = useBreadcrumbs()
</script>

<template>
  <Breadcrumb>
    <BreadcrumbList>
      <template v-for="(crumb, index) in crumbs" :key="`${index}-${crumb.title}`">
        <BreadcrumbSeparator v-if="index > 0" class="hidden md:block" />
        <BreadcrumbItem :class="index < crumbs.length - 1 ? 'hidden md:inline-flex' : ''">
          <BreadcrumbPage v-if="index === crumbs.length - 1">{{ crumb.title }}</BreadcrumbPage>
          <BreadcrumbLink v-else-if="crumb.to" as-child>
            <RouterLink :to="crumb.to">{{ crumb.title }}</RouterLink>
          </BreadcrumbLink>
          <span v-else class="text-muted-foreground">{{ crumb.title }}</span>
        </BreadcrumbItem>
      </template>
    </BreadcrumbList>
  </Breadcrumb>
</template>
