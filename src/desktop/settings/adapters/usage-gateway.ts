import type {
  BudgetsSetParams,
  ClientGroups,
  UsageGetSummaryResult,
} from "@nessa/client/internal"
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

type BudgetScopeRef = BudgetsSetParams["scope"]
type WireUsageRow = UsageGetSummaryResult["total"]

export type UsageCalls = Pick<ClientGroups, "account">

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
    chats: row.sessionsCreated,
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
  connected: () => Promise<UsageCalls>
  newId: () => string
}): UsageGateway {
  const account = async () => (await connected()).account
  return {
    async limits() {
      const calls = await account()
      for (let attempt = 0; attempt < 4; attempt += 1) {
        const items: Limits["limits"][number][] = []
        let revision: number | undefined
        let after: string | undefined
        for (;;) {
          const page = await calls.listBudgets(after === undefined ? {} : { after })
          if (revision === undefined) revision = page.revision
          else if (page.revision !== revision) break
          for (const each of page.items) {
            const scope = scopeOf(each.scope)
            if (scope) {
              items.push({
                scope,
                period: each.period,
                limitMicros: each.limitMicros,
                spentMicros: each.spentMicros,
                periodEndMs: each.periodEndMs,
              })
            }
          }
          if (page.next === undefined || page.next === after) {
            return { revision, limits: items }
          }
          after = page.next
        }
      }
      throw new Error("budgets moved while reading pages")
    },
    async change(revision, change) {
      const calls = await account()
      const once = { requestId: newId() }
      const asked = {
        ifRevision: revision,
        scope: refOf(change.scope),
        period: change.period,
      }
      const answer =
        change.kind === "set"
          ? await calls.setBudget({ ...asked, limitMicros: change.limitMicros }, once)
          : await calls.deleteBudget(asked, once)
      return answer.revision
    },
    async summary(window, grouping, teamId) {
      const calls = await account()
      const answer = await calls.getUsageSummary({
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
      const calls = await account()
      const asked = days.filter((day) => day <= through)
      const costs = new Map<string, number>()
      for (let at = 0; at < asked.length; at += daysAtOnce)
        await Promise.all(
          asked.slice(at, at + daysAtOnce).map(async (day) => {
            const answer = await calls.getUsageSummary({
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
