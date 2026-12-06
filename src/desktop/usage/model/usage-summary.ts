import type { LimitScope } from "./limits"

export type UsageGrouping = "team" | "person"

export interface UsageCounts {
  readonly costMicros: number
  readonly chats: number
  readonly created: number
  readonly closed: number
}

export interface UsageRow extends UsageCounts {
  readonly subject: LimitScope
}

export interface UsageSummary {
  readonly total: UsageCounts
  readonly rows: readonly UsageRow[]
  readonly unattributedMicros?: number
  readonly complete: boolean
}

export interface DayCost {
  readonly day: string
  readonly costMicros: number | undefined
}

export function byCost(rows: readonly UsageRow[]): readonly UsageRow[] {
  return [...rows].sort((a, b) => b.costMicros - a.costMicros)
}

export function barShares(days: readonly DayCost[]): readonly number[] {
  const most = Math.max(0, ...days.map((each) => each.costMicros ?? 0))
  return days.map((each) => (most > 0 ? (each.costMicros ?? 0) / most : 0))
}
