/**
 * Every chart in the app: what it is called, which filters it takes and what it is drawn from.
 * Shared by the Visualizations and Reports pages and by dashboards. How a chart is drawn is in
 * `components/charts/chartViews.ts`, so this list loads no charting code.
 */
export type ChartSource = 'insights' | 'month' | 'budget' | 'report'

export interface ChartInfo {
  id: string
  title: string
  /** One line for the list of things to add. */
  summary: string
  group: 'visualizations' | 'reports'
  source: ChartSource
  /** Takes a period; the others always show the current month or the last 12 months. */
  period: boolean
  /** Can show one account only. */
  account: boolean
  /** Spans both columns on a tablet unless changed. */
  wide: boolean
}

export const CHARTS = [
  { id: 'flow', title: 'Where the money went', summary: 'Income flowing into spending and what was left.', group: 'visualizations', source: 'insights', period: true, account: true, wide: true },
  { id: 'month-to-date', title: 'This month so far', summary: 'Running total against last month and the 3-month average.', group: 'visualizations', source: 'month', period: false, account: true, wide: false },
  { id: 'monthly-budget', title: 'Monthly budget', summary: 'Your monthly budget and spending over the last 12 months.', group: 'visualizations', source: 'budget', period: false, account: false, wide: false },
  { id: 'groups', title: 'Spending by group', summary: 'Boxes sized by category and group.', group: 'visualizations', source: 'insights', period: true, account: true, wide: false },
  { id: 'daily', title: 'Daily spending', summary: 'A calendar where darker days cost more.', group: 'visualizations', source: 'insights', period: true, account: true, wide: true },
  { id: 'payees', title: 'Top payees', summary: 'Who you paid most.', group: 'visualizations', source: 'insights', period: true, account: true, wide: false },
  { id: 'tags', title: 'Spending by tag', summary: 'Spending carrying each tag.', group: 'visualizations', source: 'insights', period: true, account: true, wide: false },
  { id: 'weekdays', title: 'Spending by weekday', summary: 'Average spent on each day of the week.', group: 'visualizations', source: 'insights', period: true, account: true, wide: false },
  { id: 'income', title: 'Income sources', summary: 'Money in by income category.', group: 'visualizations', source: 'insights', period: true, account: true, wide: false },
  { id: 'balances', title: 'Account balances', summary: 'Balances at the end of every month.', group: 'visualizations', source: 'insights', period: true, account: true, wide: true },
  { id: 'report-spending', title: 'Spending by category', summary: 'The largest categories as a ring.', group: 'reports', source: 'report', period: true, account: false, wide: false },
  { id: 'report-flow', title: 'Income vs expense', summary: 'Money in and out for each month.', group: 'reports', source: 'report', period: true, account: false, wide: false },
  { id: 'report-cash', title: 'Cash flow', summary: 'What each month added or took, and the running total.', group: 'reports', source: 'report', period: true, account: false, wide: false },
  { id: 'report-worth', title: 'Net worth', summary: 'Assets, debts and net worth by month.', group: 'reports', source: 'report', period: true, account: false, wide: false },
  { id: 'report-trends', title: 'Spending trends', summary: 'Your five largest categories month by month.', group: 'reports', source: 'report', period: true, account: false, wide: false },
] as const satisfies readonly ChartInfo[]

export type ChartId = (typeof CHARTS)[number]['id']

export function chartInfo(id: ChartId): ChartInfo & { id: ChartId } {
  return CHARTS.find((c) => c.id === id)!
}
