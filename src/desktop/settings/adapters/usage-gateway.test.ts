import { describe, expect, it } from "vitest"
import type { UsageGetSummaryParams, UsageGetSummaryResult } from "@nessa/client/internal"
import { answeringClient } from "@nessa/client/testing"
import { usageGateway } from "./usage-gateway"

const zero = {
  subject: { kind: "organization" as const },
  costMicros: 0,
  requests: 0,
  turns: 0,
  sessionsActive: 0,
  sessionsCreated: 0,
  issuesCreated: 0,
  issuesClosed: 0,
}

function over(answer: (params: UsageGetSummaryParams) => Partial<UsageGetSummaryResult>) {
  const { calls, asked } = answeringClient({
    "budgets.list": () => ({
      revision: 7,
      items: [
        {
          scope: { kind: "team", id: "design" },
          period: "month",
          limitMicros: 400_000_000,
          spentMicros: 212_400_000,
          reservedMicros: 2_000_000,
          periodEndMs: 99,
          revision: 6,
        },
        {
          scope: { kind: "team" },
          period: "day",
          limitMicros: 1,
          spentMicros: 0,
          reservedMicros: 0,
          periodEndMs: 99,
          revision: 6,
        },
      ],
    }),
    "budgets.set": () => ({ revision: 8 }),
    "budgets.delete": () => ({ revision: 9 }),
    "usage.getSummary": (params) => ({
      from: params.from,
      to: params.to,
      asOfMs: 1,
      reconciledThrough: null,
      rows: [],
      total: zero,
      ...answer(params),
    }),
  })
  let minted = 0
  const gateway = usageGateway({
    connected: async () => calls,
    newId: () => `id-${(minted += 1)}`,
  })
  return { gateway, asked: () => asked.map(({ params }) => params) }
}

describe("usage gateway", () => {
  it("reads limits in the window's words and leaves out a scope with no id", async () => {
    const { gateway } = over(() => ({}))
    expect(await gateway.limits()).toEqual({
      revision: 7,
      limits: [
        {
          scope: { kind: "team", id: "design" },
          period: "month",
          limitMicros: 400_000_000,
          spentMicros: 212_400_000,
          periodEndMs: 99,
        },
      ],
    })
  })

  it("walks every page of budgets.list and restarts if revision moves mid-read", async () => {
    let callsSeen = 0
    const { calls, asked } = answeringClient({
      "budgets.list": (params) => {
        callsSeen += 1
        if (callsSeen === 1) {
          return {
            revision: 7,
            items: [
              {
                scope: { kind: "organization" },
                period: "month",
                limitMicros: 10,
                spentMicros: 1,
                reservedMicros: 0,
                periodEndMs: 99,
                revision: 7,
              },
            ],
            next: "organization:month:",
          }
        }
        if (callsSeen === 2) {
          return {
            revision: 8,
            items: [],
          }
        }
        if (params.after === undefined) {
          return {
            revision: 8,
            items: [
              {
                scope: { kind: "organization" },
                period: "month",
                limitMicros: 20,
                spentMicros: 2,
                reservedMicros: 0,
                periodEndMs: 99,
                revision: 8,
              },
            ],
            next: "organization:month:",
          }
        }
        return {
          revision: 8,
          items: [
            {
              scope: { kind: "person", id: "noor" },
              period: "day",
              limitMicros: 5,
              spentMicros: 1,
              reservedMicros: 0,
              periodEndMs: 99,
              revision: 8,
            },
          ],
        }
      },
    })
    const gateway = usageGateway({
      connected: async () => calls,
      newId: () => "id-1",
    })
    expect(await gateway.limits()).toEqual({
      revision: 8,
      limits: [
        {
          scope: { kind: "organization" },
          period: "month",
          limitMicros: 20,
          spentMicros: 2,
          periodEndMs: 99,
        },
        {
          scope: { kind: "person", id: "noor" },
          period: "day",
          limitMicros: 5,
          spentMicros: 1,
          periodEndMs: 99,
        },
      ],
    })
    expect(asked.map(({ params }) => params)).toEqual([
      {},
      { after: "organization:month:" },
      {},
      { after: "organization:month:" },
    ])
  })

  it("[USAGE-002|test|names-revision-and-one-request-id] sends each change at the revision given, under an id minted once", async () => {
    const { gateway, asked } = over(() => ({}))
    const scope = { kind: "person" as const, id: "noor" }
    expect(
      await gateway.change(7, {
        kind: "set",
        scope,
        period: "day",
        limitMicros: 5_000_000,
      }),
    ).toBe(8)
    expect(
      await gateway.change(8, {
        kind: "remove",
        scope: { kind: "organization" },
        period: "month",
      }),
    ).toBe(9)
    expect(asked()).toEqual([
      { requestId: "id-1", ifRevision: 7, scope, period: "day", limitMicros: 5_000_000 },
      {
        requestId: "id-2",
        ifRevision: 8,
        scope: { kind: "organization" },
        period: "month",
      },
    ])
  })

  it("[USAGE-005|test|rows-as-answered] asks by team, or by person inside one team, and keeps the gateway's numbers", async () => {
    const { gateway, asked } = over((params) => ({
      total: {
        ...zero,
        costMicros: 90,
        sessionsCreated: 3,
        issuesCreated: 2,
        issuesClosed: 1,
      },
      rows: [
        {
          ...zero,
          subject: { kind: params.by === "team" ? "team" : "person", id: "a" },
          costMicros: 60,
          sessionsCreated: 2,
        },
      ],
      ...(params.by === "team" ? { unattributedMicros: 5, next: "more" } : {}),
    }))
    const window = { from: "2026-12-01", to: "2027-01-01" }
    expect(await gateway.summary(window, "team")).toEqual({
      total: { costMicros: 90, chats: 3, created: 2, closed: 1 },
      rows: [
        {
          subject: { kind: "team", id: "a" },
          costMicros: 60,
          chats: 2,
          created: 0,
          closed: 0,
        },
      ],
      unattributedMicros: 5,
      complete: false,
    })
    expect((await gateway.summary(window, "team", "design")).complete).toBe(true)
    expect(asked()).toEqual([
      { ...window, by: "team" },
      { ...window, by: "person", teamId: "design" },
    ])
  })

  it("[USAGE-005|test|bars-per-day] asks one total per day up to today and leaves later days empty", async () => {
    const { gateway, asked } = over((params) => ({
      total: { ...zero, costMicros: Number(params.from.slice(-2)) },
    }))
    const days = ["2026-12-30", "2026-12-31", "2027-01-01"]
    expect(await gateway.days(days, "2026-12-31")).toEqual([
      { day: "2026-12-30", costMicros: 30 },
      { day: "2026-12-31", costMicros: 31 },
      { day: "2027-01-01", costMicros: undefined },
    ])
    expect(asked()).toEqual([
      { from: "2026-12-30", to: "2026-12-31", by: "organization" },
      { from: "2026-12-31", to: "2027-01-01", by: "organization" },
    ])
    await gateway.days(["2026-12-30"], "2026-12-31", "design")
    expect(asked().at(-1)).toEqual({
      from: "2026-12-30",
      to: "2026-12-31",
      by: "person",
      teamId: "design",
    })
  })
})
