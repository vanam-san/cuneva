import type { AccountType } from '@/services/ledger'

export const TYPE_LABEL: Record<AccountType, string> = {
  cash: 'Cash',
  checking: 'Bank (current)',
  savings: 'Bank (savings)',
  emergency_fund: 'Emergency fund / runway',
  credit_card: 'Credit card',
  loan: 'Loan',
  investment: 'Investment',
  asset: 'Other asset',
  other: 'Other',
}
