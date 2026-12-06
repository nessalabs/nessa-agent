export type LimitScope =
  | { readonly kind: "organization" }
  | { readonly kind: "team"; readonly id: string }
  | { readonly kind: "person"; readonly id: string }

export type LimitPeriod = "day" | "month"

export const limitPeriods: readonly LimitPeriod[] = ["day", "month"]

export interface CostLimit {
  readonly scope: LimitScope
  readonly period: LimitPeriod
  readonly limitMicros: number
  readonly spentMicros: number
  readonly periodEndMs: number
}

export interface Limits {
  readonly revision: number
  readonly limits: readonly CostLimit[]
}

export function scopeKey(scope: LimitScope): string {
  return scope.kind === "organization" ? "organization" : `${scope.kind}:${scope.id}`
}

export function sameScope(a: LimitScope, b: LimitScope): boolean {
  return scopeKey(a) === scopeKey(b)
}

export function limitOf(
  limits: readonly CostLimit[],
  scope: LimitScope,
  period: LimitPeriod,
): CostLimit | undefined {
  return limits.find((each) => each.period === period && sameScope(each.scope, scope))
}

export function spentShare(limit: CostLimit): number {
  if (limit.limitMicros <= 0) return 1
  return Math.min(1, Math.max(0, limit.spentMicros / limit.limitMicros))
}

export function reached(limit: CostLimit): boolean {
  return limit.spentMicros >= limit.limitMicros
}

export function fullestOf(
  limits: readonly CostLimit[],
  scope: LimitScope,
): CostLimit | undefined {
  let fullest: CostLimit | undefined
  for (const period of limitPeriods) {
    const limit = limitOf(limits, scope, period)
    if (limit && (!fullest || spentShare(limit) >= spentShare(fullest))) fullest = limit
  }
  return fullest
}

export function shareText(limit: CostLimit): string {
  return reached(limit) ? "Reached" : `${Math.floor(spentShare(limit) * 100)}%`
}

export const periodWords: Readonly<Record<LimitPeriod, string>> = {
  day: "a day",
  month: "a month",
}

const resetDay = new Intl.DateTimeFormat("en-US", {
  month: "short",
  day: "numeric",
  timeZone: "UTC",
})

export function resetText(limit: CostLimit): string {
  return `resets ${resetDay.format(limit.periodEndMs)}`
}
