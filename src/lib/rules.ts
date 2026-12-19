import type { AmountDirection, AmountOp, Rule, RuleCondition, RuleMode, TextOp } from '@/services/ledger'

/**
 * Rule matching: a copy of `src-tauri/src/services/rules.rs` for the browser preview. The Rust
 * engine is the source of truth; both run the shared cases in
 * `src-tauri/tests/fixtures/rules-schedules-cases.json`.
 *
 * Rules run in order, in two steps: first the payee (the first matching rule that sets one
 * wins), then the category and tags, matched again against the cleaned payee's name. In
 * `fillEmpty` mode a rule only fills an empty payee or category. Tags are only added.
 */

export interface Subject {
  /** The payee's name and, for an imported line, the bank's own text. */
  payeeTexts: string[]
  notes: string
  amount: number
  accountId: string
}

export interface Current {
  payeeId: string | null
  categoryId: string | null
  tagIds: string[]
}

export interface Outcome {
  payeeId: string | null
  categoryId: string | null
  tagIds: string[]
  ruleIds: string[]
}

export function normalize(text: string): string {
  return text.trim().split(/\s+/).filter(Boolean).join(' ').toLowerCase()
}

export function textMatches(op: TextOp, haystack: string, needle: string): boolean {
  const h = normalize(haystack)
  const n = normalize(needle)
  if (!n) return false
  switch (op) {
    case 'is':
      return h === n
    case 'contains':
      return h.includes(n)
    case 'startsWith':
      return h.startsWith(n)
    case 'endsWith':
      return h.endsWith(n)
  }
}

function compare(op: AmountOp, left: number, right: number): boolean {
  switch (op) {
    case 'eq':
      return left === right
    case 'lt':
      return left < right
    case 'lte':
      return left <= right
    case 'gt':
      return left > right
    case 'gte':
      return left >= right
  }
}

export function amountMatches(op: AmountOp, value: number, direction: AmountDirection | undefined | null, amount: number): boolean {
  if (!direction) return compare(op, amount, value)
  if (direction === 'expense') return amount < 0 && compare(op, -amount, value)
  return amount > 0 && compare(op, amount, value)
}

export function conditionMatches(c: RuleCondition, s: Subject): boolean {
  switch (c.field) {
    case 'payee':
      return s.payeeTexts.some((t) => textMatches(c.op, t, c.value))
    case 'notes':
      return textMatches(c.op, s.notes, c.value)
    case 'amount':
      return amountMatches(c.op, c.value, c.direction, s.amount)
    case 'account':
      return c.accountId === s.accountId
  }
}

export function ruleMatches(rule: Pick<Rule, 'matchMode' | 'conditions'>, s: Subject): boolean {
  if (!rule.conditions.length) return false
  return rule.matchMode === 'any' ? rule.conditions.some((c) => conditionMatches(c, s)) : rule.conditions.every((c) => conditionMatches(c, s))
}

/** Run `rules` (list order; disabled ones skipped) on one transaction. */
export function runRules(
  rules: Rule[],
  subject: Subject,
  current: Current,
  mode: RuleMode,
  canCategorize: boolean,
  payeeName: (id: string) => string | undefined,
): Outcome {
  const out: Outcome = { payeeId: null, categoryId: null, tagIds: [], ruleIds: [] }
  const credit = (id: string) => {
    if (!out.ruleIds.includes(id)) out.ruleIds.push(id)
  }
  const enabled = rules.filter((r) => r.enabled)
  const s: Subject = { ...subject, payeeTexts: [...subject.payeeTexts] }

  if (mode === 'overwrite' || current.payeeId === null) {
    for (const rule of enabled) {
      if (!ruleMatches(rule, s)) continue
      const action = rule.actions.find((a) => a.action === 'setPayee')
      if (!action || action.action !== 'setPayee') continue
      if (current.payeeId !== action.payeeId) {
        out.payeeId = action.payeeId
        credit(rule.id)
        const name = payeeName(action.payeeId)
        if (name) s.payeeTexts.push(name)
      }
      break
    }
  }

  let categoryTaken = !(canCategorize && (mode === 'overwrite' || current.categoryId === null))
  for (const rule of enabled) {
    if (!ruleMatches(rule, s)) continue
    if (!categoryTaken) {
      const action = rule.actions.find((a) => a.action === 'setCategory')
      if (action && action.action === 'setCategory') {
        categoryTaken = true
        if (current.categoryId !== action.categoryId) {
          out.categoryId = action.categoryId
          credit(rule.id)
        }
      }
    }
    for (const action of rule.actions) {
      if (action.action !== 'addTags') continue
      for (const tag of action.tagIds) {
        if (!current.tagIds.includes(tag) && !out.tagIds.includes(tag)) {
          out.tagIds.push(tag)
          credit(rule.id)
        }
      }
    }
  }
  return out
}

export function isEmptyOutcome(o: Outcome): boolean {
  return o.payeeId === null && o.categoryId === null && o.tagIds.length === 0
}

export const TEXT_OP_LABEL: Record<TextOp, string> = {
  is: 'is',
  contains: 'contains',
  startsWith: 'starts with',
  endsWith: 'ends with',
}

export const AMOUNT_OP_LABEL: Record<AmountOp, string> = {
  eq: 'is exactly',
  lt: 'is less than',
  lte: 'is at most',
  gt: 'is more than',
  gte: 'is at least',
}

export interface RuleNames {
  payee: (id: string) => string | undefined
  category: (id: string) => string | undefined
  tag: (id: string) => string | undefined
  account: (id: string) => string | undefined
  /** Minor units as text, e.g. ₹500.00. */
  money: (minor: number) => string
}

export function describeCondition(c: RuleCondition, n: RuleNames): string {
  switch (c.field) {
    case 'payee':
      return `payee ${TEXT_OP_LABEL[c.op]} “${c.value}”`
    case 'notes':
      return `notes ${TEXT_OP_LABEL[c.op]} “${c.value}”`
    case 'amount':
      if (!c.direction) return `amount ${AMOUNT_OP_LABEL[c.op]} ${n.money(c.value)}`
      return `${c.direction === 'expense' ? 'money out' : 'money in'} ${AMOUNT_OP_LABEL[c.op]} ${n.money(c.value)}`
    case 'account':
      return `account is ${n.account(c.accountId) ?? 'a deleted account'}`
  }
}

export function describeAction(a: Rule['actions'][number], n: RuleNames): string {
  switch (a.action) {
    case 'setCategory':
      return `category ${n.category(a.categoryId) ?? '(deleted)'}`
    case 'setPayee':
      return `payee ${n.payee(a.payeeId) ?? '(deleted)'}`
    case 'addTags':
      return `tags ${a.tagIds.map((t) => n.tag(t) ?? '(deleted)').join(', ')}`
  }
}

/** "If payee contains “swiggy” and money out is more than ₹500.00 → category Food". */
export function describeRule(rule: Pick<Rule, 'matchMode' | 'conditions' | 'actions'>, n: RuleNames): string {
  const joiner = rule.matchMode === 'any' ? ' or ' : ' and '
  return `If ${rule.conditions.map((c) => describeCondition(c, n)).join(joiner)} → ${rule.actions.map((a) => describeAction(a, n)).join(', ')}`
}
