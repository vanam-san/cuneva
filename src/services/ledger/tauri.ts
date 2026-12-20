import { invoke } from '@tauri-apps/api/core'
import type { LedgerBackend } from './types'

/** The ledger over IPC: typed wrappers for the commands in `src-tauri/src/commands/{ledger,planning}.rs`. */
export const tauriLedger: LedgerBackend = {
  kind: 'tauri',

  metaInfo: () => invoke('meta_info'),

  currencyList: () => invoke('currency_list'),
  currencySetEnabled: (code, enabled) => invoke('currency_set_enabled', { code, enabled }),
  currencySetBase: (code) => invoke('currency_set_base', { code }),
  rateList: (fromCurrency) => invoke('rate_list', { fromCurrency: fromCurrency ?? null }),
  rateSet: (input) => invoke('rate_set', { input }),
  rateDelete: (id) => invoke('rate_delete', { id }),
  rateFind: (fromCurrency, toCurrency, date) => invoke('rate_find', { fromCurrency, toCurrency, date }),
  rateInEffect: (fromCurrency, toCurrency, date) => invoke('rate_in_effect', { fromCurrency, toCurrency, date }),

  accountList: (includeArchived = false) => invoke('account_list', { includeArchived }),
  accountCreate: (input) => invoke('account_create', { input }),
  accountUpdate: (id, input) => invoke('account_update', { id, input }),
  accountSetArchived: (id, archived) => invoke('account_set_archived', { id, archived }),
  accountDelete: (id) => invoke('account_delete', { id }),

  categoryTree: () => invoke('category_tree'),
  categoryGroupCreate: (input) => invoke('category_group_create', { input }),
  categoryGroupUpdate: (id, input) => invoke('category_group_update', { id, input }),
  categoryGroupDelete: (id) => invoke('category_group_delete', { id }),
  categoryCreate: (input) => invoke('category_create', { input }),
  categoryUpdate: (id, input) => invoke('category_update', { id, input }),
  categoryDelete: (id) => invoke('category_delete', { id }),

  payeeList: () => invoke('payee_list'),
  payeeCreate: (input) => invoke('payee_create', { input }),
  payeeUpdate: (id, input) => invoke('payee_update', { id, input }),
  payeeDelete: (id) => invoke('payee_delete', { id }),
  payeeMerge: (input) => invoke('payee_merge', { input }),
  payeeUsualCategory: (id) => invoke('payee_usual_category', { id }),

  tagList: () => invoke('tag_list'),
  tagCreate: (input) => invoke('tag_create', { input }),
  tagUpdate: (id, input) => invoke('tag_update', { id, input }),
  tagDelete: (id) => invoke('tag_delete', { id }),

  transactionList: (filter = {}) => invoke('transaction_list', { filter }),
  transactionGet: (id) => invoke('transaction_get', { id }),
  transactionCreate: (input) => invoke('transaction_create', { input }),
  transactionUpdate: (id, input) => invoke('transaction_update', { id, input }),
  transactionDelete: (id) => invoke('transaction_delete', { id }),
  transferCreate: (input) => invoke('transfer_create', { input }),
  transferUpdate: (transferId, input) => invoke('transfer_update', { transferId, input }),
  transactionSummary: (filter = {}) => invoke('transaction_summary', { filter }),
  transactionBulkUpdate: (change) => invoke('transaction_bulk_update', { change }),
  transactionBulkDelete: (ids) => invoke('transaction_bulk_delete', { ids }),
  accountReconcile: (input) => invoke('account_reconcile', { input }),

  balanceAccounts: (asOf) => invoke('balance_accounts', { asOf: asOf ?? null }),
  balanceTotals: (asOf) => invoke('balance_totals', { asOf: asOf ?? null }),

  budgetMonth: (month) => invoke('budget_month', { month }),
  budgetSet: (entry) => invoke('budget_set', { entry }),
  budgetView: (month) => invoke('budget_view', { month }),
  budgetCopyLastMonth: (month) => invoke('budget_copy_last_month', { month }),
  budgetMonthlySet: (month, amount) => invoke('budget_monthly_set', { month, amount }),
  budgetMonthlyHistory: (to, months) => invoke('budget_monthly_history', { to, months }),
  reportRun: (input) => invoke('report_run', { input }),
  insightsRun: (input) => invoke('insights_run', { input }),

  ruleList: () => invoke('rule_list'),
  ruleCreate: (input) => invoke('rule_create', { input }),
  ruleUpdate: (id, input) => invoke('rule_update', { id, input }),
  ruleDelete: (id) => invoke('rule_delete', { id }),
  ruleReorder: (ids) => invoke('rule_reorder', { ids }),

  scheduleList: () => invoke('schedule_list'),
  scheduleCreate: (input) => invoke('schedule_create', { input }),
  scheduleUpdate: (id, input) => invoke('schedule_update', { id, input }),
  scheduleDelete: (id) => invoke('schedule_delete', { id }),

  rulePreview: (ruleId, input, fromDate, mode) => invoke('rule_preview', { ruleId, input, fromDate, mode }),
  ruleApply: (id, fromDate, mode) => invoke('rule_apply', { id, fromDate, mode }),
  scheduleUpcoming: (today, days) => invoke('schedule_upcoming', { today, days }),
  schedulePost: (id, date, edit) => invoke('schedule_post', { id, date, edit: edit ?? null }),
  scheduleSkip: (id, date) => invoke('schedule_skip', { id, date }),
  scheduleAutoPost: (today, confirmGap) => invoke('schedule_auto_post', { today, confirmGap: confirmGap ?? false }),
}
