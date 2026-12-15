import { CalendarDate, getLocalTimeZone, type DateValue } from '@internationalized/date'

/** Convert between JS Date (local midnight) and @internationalized CalendarDate. */
export const toCalendarDate = (d: Date): CalendarDate => new CalendarDate(d.getFullYear(), d.getMonth() + 1, d.getDate())
export const fromDateValue = (d: DateValue): Date => d.toDate(getLocalTimeZone())

export interface DateRangeValue {
  start?: Date
  end?: Date
}
