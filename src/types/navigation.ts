import type { Component } from 'vue'

/** Development phase in which a section's full implementation lands. */
export type DeliveryPhase = 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9

export interface NavLeaf {
  /** URL segment below the parent section, e.g. `general` in `/settings/general`. */
  slug: string
  title: string
}

export interface NavSection {
  /** Stable id; also the route name. */
  id: string
  title: string
  /** Absolute path of the section root, e.g. `/budget`. */
  path: string
  icon: Component
  description: string
  /** Feature list shown on the section page and searched by the command palette. */
  features: string[]
  phase: DeliveryPhase
  children?: NavLeaf[]
  /** Shown in the Android bottom navigation bar. */
  mobilePrimary?: boolean
  /** Desktop-only or platform-specific notes. */
  badge?: string
}

export interface NavGroup {
  id: string
  title: string
  sections: NavSection[]
}
