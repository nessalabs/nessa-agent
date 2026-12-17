import type { VisitRow } from "./browser-everyday"

export type HistoryGroup = {
  readonly id: string
  readonly label: string
  readonly rows: readonly VisitRow[]
}

const dayMs = 86_400_000
const dated = new Intl.DateTimeFormat("en-US", {
  weekday: "long",
  month: "long",
  day: "numeric",
})
const datedYear = new Intl.DateTimeFormat("en-US", {
  weekday: "long",
  month: "long",
  day: "numeric",
  year: "numeric",
})
const clock = new Intl.DateTimeFormat("en-US", { hour: "numeric", minute: "2-digit" })

function startOfDay(at: number): number {
  const day = new Date(at)
  day.setHours(0, 0, 0, 0)
  return day.getTime()
}

/** A day's heading, as a browser's history names it. */
export function dayLabel(at: number, now: number): string {
  const days = Math.round((startOfDay(now) - startOfDay(at)) / dayMs)
  if (days <= 0) return "Today"
  if (days === 1) return "Yesterday"
  return new Date(at).getFullYear() === new Date(now).getFullYear()
    ? dated.format(at)
    : datedYear.format(at)
}

/** The time a visit was made, beside its row. */
export function visitTime(at: number): string {
  return clock.format(at)
}

/**
 * Visits, newest first, in one group per local day. Rows keep the order they
 * came in; a row out of order starts no second group for a day already seen.
 */
export function historyGroups(rows: readonly VisitRow[], now: number): HistoryGroup[] {
  const groups: { id: string; label: string; rows: VisitRow[] }[] = []
  const byDay = new Map<number, { id: string; label: string; rows: VisitRow[] }>()
  for (const row of rows) {
    const day = startOfDay(row.at)
    let group = byDay.get(day)
    if (!group) {
      group = { id: String(day), label: dayLabel(row.at, now), rows: [] }
      byDay.set(day, group)
      groups.push(group)
    }
    group.rows.push(row)
  }
  return groups
}
