import type { BudgetApi } from "@nessa/client"
import type {
  DayCost,
  LimitChange,
  Limits,
  LimitScope,
  UsageCounts,
  UsageGrouping,
  UsageSummary,
  UsageWindow,
} from "../../usage"

export type BudgetScopeRef = Parameters<BudgetApi["set"]>[2]

export interface WireUsageRow {
  readonly subject: BudgetScopeRef
  readonly costMicros: number
  readonly chatsCreated: number
  readonly issuesCreated: number
  readonly issuesClosed: number
}

export interface UsageSummaryParams {
  readonly from: string
  readonly to: string
  readonly by: "organization" | "team" | "person"
  readonly teamId?: string
}

export interface UsageSummaryResult {
  readonly total: WireUsageRow
  readonly rows: readonly WireUsageRow[]
  readonly unattributedMicros?: number
  readonly next?: string
}

export interface UsageSummaryApi {
  summary(params: UsageSummaryParams): Promise<UsageSummaryResult>
}

export interface UsageClient {
  readonly budgets?: BudgetApi
  readonly usage?: UsageSummaryApi
}

export interface UsageGateway {
  limits(): Promise<Limits>
  change(revision: number, change: LimitChange): Promise<number>
  summary(
    window: UsageWindow,
    grouping: UsageGrouping,
    teamId?: string,
  ): Promise<UsageSummary>
  days(
    days: readonly string[],
    through: string,
    teamId?: string,
  ): Promise<readonly DayCost[]>
}

export class UsageUnavailable extends Error {
  constructor() {
    super("This gateway has no usage or limits")
  }
}

const daysAtOnce = 6

function scopeOf(ref: BudgetScopeRef): LimitScope | undefined {
  if (ref.kind === "organization") return { kind: "organization" }
  return ref.id === undefined ? undefined : { kind: ref.kind, id: ref.id }
}

function refOf(scope: LimitScope): BudgetScopeRef {
  return scope.kind === "organization"
    ? { kind: "organization" }
    : { kind: scope.kind, id: scope.id }
}

function countsOf(row: WireUsageRow): UsageCounts {
  return {
    costMicros: row.costMicros,
    chats: row.chatsCreated,
    created: row.issuesCreated,
    closed: row.issuesClosed,
  }
}

function nextDay(day: string): string {
  return new Date(Date.parse(`${day}T00:00:00Z`) + 86_400_000).toISOString().slice(0, 10)
}

export function usageGateway({
  connected,
  newId,
}: {
  connected: () => Promise<UsageClient>
  newId: () => string
}): UsageGateway {
  const budgetApi = async () => {
    const { budgets } = await connected()
    if (!budgets) throw new UsageUnavailable()
    return budgets
  }
  const usageApi = async () => {
    const { usage } = await connected()
    if (!usage) throw new UsageUnavailable()
    return usage
  }
  return {
    async limits() {
      const budgets = await budgetApi()
      const { revision, limits } = await budgets.list()
      return {
        revision,
        limits: limits.flatMap((each) => {
          const scope = scopeOf(each.scope)
          return scope
            ? [
                {
                  scope,
                  period: each.period,
                  limitMicros: each.limitMicros,
                  spentMicros: each.spentMicros,
                  periodEndMs: each.periodEndMs,
                },
              ]
            : []
        }),
      }
    },
    async change(revision, change) {
      const budgets = await budgetApi()
      const requestId = newId()
      const scope = refOf(change.scope)
      const answer =
        change.kind === "set"
          ? await budgets.set(
              requestId,
              revision,
              scope,
              change.period,
              change.limitMicros,
            )
          : await budgets.remove(requestId, revision, scope, change.period)
      return answer.revision
    },
    async summary(window, grouping, teamId) {
      const usage = await usageApi()
      const answer = await usage.summary({
        from: window.from,
        to: window.to,
        by: teamId === undefined ? grouping : "person",
        ...(teamId === undefined ? {} : { teamId }),
      })
      return {
        total: countsOf(answer.total),
        rows: answer.rows.flatMap((row) => {
          const subject = scopeOf(row.subject)
          return subject ? [{ subject, ...countsOf(row) }] : []
        }),
        ...(answer.unattributedMicros === undefined
          ? {}
          : { unattributedMicros: answer.unattributedMicros }),
        complete: answer.next === undefined,
      }
    },
    async days(days, through, teamId) {
      const usage = await usageApi()
      const asked = days.filter((day) => day <= through)
      const costs = new Map<string, number>()
      for (let at = 0; at < asked.length; at += daysAtOnce)
        await Promise.all(
          asked.slice(at, at + daysAtOnce).map(async (day) => {
            const answer = await usage.summary({
              from: day,
              to: nextDay(day),
              by: teamId === undefined ? "organization" : "person",
              ...(teamId === undefined ? {} : { teamId }),
            })
            costs.set(day, answer.total.costMicros)
          }),
        )
      return days.map((day) => ({ day, costMicros: costs.get(day) }))
    },
  }
}
