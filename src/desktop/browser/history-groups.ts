import { dayLabel, startOfDay } from "../model/day-label"
import type { VisitRow } from "./browser-everyday"

export type HistoryGroup = {
  readonly id: string
  readonly label: string
  readonly rows: readonly VisitRow[]
}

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
