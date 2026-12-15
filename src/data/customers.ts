import { createRng } from '@/lib/random'
import { demoPerson } from './dashboard'

export type CustomerStatus = 'active' | 'trial' | 'churned' | 'paused'
export interface Customer {
  id: string
  name: string
  email: string
  company: string
  plan: 'Starter' | 'Pro' | 'Team' | 'Enterprise'
  status: CustomerStatus
  seats: number
  mrr: number
  joined: string // ISO date
}

export const CUSTOMER_STATUSES: CustomerStatus[] = ['active', 'trial', 'paused', 'churned']
const COMPANIES = ['Northwind', 'Contoso', 'Globex', 'Initech', 'Umbrella', 'Hooli', 'Vandelay', 'Stark Labs', 'Wayne Tech', 'Acme', 'Soylent', 'Tyrell']
const PLANS: Customer['plan'][] = ['Starter', 'Pro', 'Team', 'Enterprise']
const PRICE: Record<Customer['plan'], number> = { Starter: 19, Pro: 49, Team: 29, Enterprise: 89 }

/** Deterministic customer list for the table demos. */
export function demoCustomers(count = 240): Customer[] {
  const rng = createRng(4242)
  return Array.from({ length: count }, (_, i) => {
    const person = demoPerson(5000 + i)
    const plan = rng.pick(PLANS)
    const seats = plan === 'Starter' ? 1 : rng.int(2, plan === 'Enterprise' ? 250 : 40)
    const joined = new Date(Date.UTC(2023, 0, 1) + rng.int(0, 1400) * 86_400_000)
    return {
      id: `C-${String(1001 + i)}`,
      name: person.name,
      email: person.email.replace('@', `${i}@`),
      company: rng.pick(COMPANIES),
      plan,
      status: rng.pick(['active', 'active', 'active', 'trial', 'paused', 'churned'] as const),
      seats,
      mrr: seats * PRICE[plan],
      joined: joined.toISOString().slice(0, 10),
    }
  })
}
