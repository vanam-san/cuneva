import { defineStore } from 'pinia'
import { computed } from 'vue'
import { usePersistentState } from '@/composables/usePersistentState'
import { DEMO_USER } from '@/config/demo'

export interface DemoSession {
  user: { name: string; email: string; bio?: string } | null
  signedInAt?: string
}

/**
 * Demonstration-only session. No credentials are verified or stored; this
 * shows UI states, not real identity management.
 */
export const useSessionStore = defineStore('session', () => {
  const { state } = usePersistentState<DemoSession>('session', {
    version: 1,
    defaults: () => ({ user: { name: DEMO_USER.name, email: DEMO_USER.email }, signedInAt: new Date().toISOString() }),
  })
  const signedIn = computed(() => !!state.value.user)

  function signIn(email: string, name?: string) {
    state.value = { user: { name: name ?? email.split('@')[0]!, email }, signedInAt: new Date().toISOString() }
  }
  function signOut() {
    state.value = { user: null }
  }
  function updateProfile(patch: Partial<NonNullable<DemoSession['user']>>) {
    if (state.value.user) state.value.user = { ...state.value.user, ...patch }
  }
  return { session: state, signedIn, signIn, signOut, updateProfile }
})
