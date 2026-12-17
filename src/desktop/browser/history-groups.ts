import { dayLabel, startOfDay } from "../model/day-label"
import type { VisitRow } from "./browser-everyday"

export type HistoryGroup = {
  readonly id: string
  readonly label: string
  readonly rows: readonly VisitRow[]
}

/**
 * Visits, newest first, in one group per local day, headed as every list in
 * the app heads its days. Rows keep the order they came in; a row out of
 * order starts no second group for a day already seen.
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
