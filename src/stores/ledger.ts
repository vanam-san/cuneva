import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { formatIndian, formatMinor } from '@/lib/money'
import { errorMessage } from '@/services/db'
import {
  ledgerBackend,
  LIABILITY_TYPES,
  type Account,
  type AccountBalance,
  type Category,
  type CategoryGroup,
  type Currency,
  type CurrencyTotal,
  type Payee,
  type Tag,
} from '@/services/ledger'
import { useSettingsStore } from '@/stores/settings'

export interface CategoryOption extends Category {
  groupName: string
  kind: CategoryGroup['kind']
}

/**
 * Reference data shared by the ledger pages: accounts with balances, categories, payees, tags
 * and currencies. Pages call `load()` on mount and `changed()` after any write, which reloads
 * this data and bumps `revision` so open registers refresh.
 */
export const useLedgerStore = defineStore('ledger', () => {
  const api = ledgerBackend()
  const preferences = useSettingsStore()
  const accounts = ref<Account[]>([])
  const balances = ref<AccountBalance[]>([])
  const totals = ref<CurrencyTotal[]>([])
  const groups = ref<CategoryGroup[]>([])
  const payees = ref<Payee[]>([])
  const tags = ref<Tag[]>([])
  const currencies = ref<Currency[]>([])
  const loaded = ref(false)
  const loading = ref(false)
  const error = ref<string | null>(null)
  /** Bumped after every change to ledger data. */
  const revision = ref(0)

  let pending: Promise<void> | null = null

  async function fetchAll() {
    const [a, b, t, g, p, tg, c] = await Promise.all([
      api.accountList(true),
      api.balanceAccounts(),
      api.balanceTotals(),
      api.categoryTree(),
      api.payeeList(),
      api.tagList(),
      api.currencyList(),
    ])
    accounts.value = a
    balances.value = b
    totals.value = t
    groups.value = g
    payees.value = p
    tags.value = tg
    currencies.value = c
  }

  /** Load once (or again with `force`). Concurrent callers share one request. */
  async function load(force = false): Promise<void> {
    if (loaded.value && !force) return
    if (pending) return pending
    loading.value = true
    error.value = null
    pending = fetchAll()
      .then(() => {
        loaded.value = true
      })
      .catch((e) => {
        error.value = errorMessage(e)
      })
      .finally(() => {
        loading.value = false
        pending = null
      })
    return pending
  }

  /** Call after any write: reloads reference data and refreshes open registers. */
  async function changed(): Promise<void> {
    revision.value++
    await load(true)
  }

  const accountById = computed(() => new Map(accounts.value.map((a) => [a.id, a])))
  const balanceById = computed(() => new Map(balances.value.map((b) => [b.accountId, b])))
  const openAccounts = computed(() => accounts.value.filter((a) => !a.archived))
  /** The default account from Settings; '' when none is chosen, or it is archived or deleted. */
  const chosenAccountId = computed(() => openAccounts.value.find((a) => a.id === preferences.settings.defaultAccountId)?.id ?? '')
  /** The account a new transaction starts on; '' without an open account. */
  const defaultAccountId = computed(() => chosenAccountId.value || (openAccounts.value[0]?.id ?? ''))
  const categoryOptions = computed<CategoryOption[]>(() =>
    groups.value.flatMap((g) => g.categories.map((c) => ({ ...c, groupName: g.name, kind: g.kind }))),
  )
  const categoryById = computed(() => new Map(categoryOptions.value.map((c) => [c.id, c])))
  const payeeById = computed(() => new Map(payees.value.map((p) => [p.id, p])))
  const tagById = computed(() => new Map(tags.value.map((t) => [t.id, t])))
  const currencyByCode = computed(() => new Map(currencies.value.map((c) => [c.code, c])))
  const baseCurrency = computed(() => currencies.value.find((c) => c.isBase)?.code ?? 'INR')
  const enabledCurrencies = computed(() => currencies.value.filter((c) => c.enabled))

  function decimals(code: string): number {
    return currencyByCode.value.get(code)?.decimals ?? 2
  }

  function accountCurrency(accountId: string): string {
    return accountById.value.get(accountId)?.currency ?? baseCurrency.value
  }

  function isLiability(account: Account): boolean {
    return LIABILITY_TYPES.includes(account.type)
  }

  return {
    accounts,
    balances,
    totals,
    groups,
    payees,
    tags,
    currencies,
    loaded,
    loading,
    error,
    revision,
    load,
    changed,
    accountById,
    balanceById,
    openAccounts,
    chosenAccountId,
    defaultAccountId,
    categoryOptions,
    categoryById,
    payeeById,
    tagById,
    currencyByCode,
    baseCurrency,
    enabledCurrencies,
    decimals,
    accountCurrency,
    isLiability,
  }
})

function locale(): string {
  try {
    return useSettingsStore().locale
  } catch {
    return 'en-IN'
  }
}

const formatters = new Map<string, Intl.NumberFormat>()

/**
 * Money in minor units as text: INR in Indian grouping (₹1,23,456.78), other currencies in the
 * language setting's style (US$1,234.56). The digits come from `formatMinor`
 * and are passed to Intl as a decimal string, so no floating-point value is ever formatted.
 */
export function formatMoney(minor: number, currency: string, decimals: number, options: { sign?: 'auto' | 'always' | 'exceptZero' } = {}): string {
  // INR always uses Indian grouping, ₹1,23,456.78, whatever the language setting (D24).
  if (currency === 'INR') return formatIndian(minor, decimals, '₹', options.sign ?? 'auto')
  const key = `${locale()}|${currency}|${decimals}|${options.sign ?? 'auto'}`
  let nf = formatters.get(key)
  if (!nf) {
    try {
      nf = new Intl.NumberFormat(locale(), {
        style: 'currency',
        currency,
        minimumFractionDigits: decimals,
        maximumFractionDigits: decimals,
        signDisplay: options.sign ?? 'auto',
      })
    } catch {
      nf = new Intl.NumberFormat(locale(), { minimumFractionDigits: decimals, maximumFractionDigits: decimals })
    }
    formatters.set(key, nf)
  }
  const text = formatMinor(minor, decimals)
  // ES2023 Intl formats a numeric string exactly; the TS lib here only declares number.
  return (nf.format as unknown as (value: string) => string)(text)
}
