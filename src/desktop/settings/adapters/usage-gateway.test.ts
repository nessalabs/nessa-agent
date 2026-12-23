import { describe, expect, it } from "vitest"
import type { BudgetApi } from "@nessa/client/internal"
import {
  usageGateway,
  UsageUnavailable,
  type UsageSummaryParams,
  type UsageSummaryResult,
} from "./usage-gateway"

const zero = {
  subject: { kind: "organization" as const },
  costMicros: 0,
  requests: 0,
  turns: 0,
  chatsActive: 0,
  chatsCreated: 0,
  issuesCreated: 0,
  issuesClosed: 0,
}

function client(answer: (params: UsageSummaryParams) => Partial<UsageSummaryResult>) {
  const sent: unknown[][] = []
  const asked: UsageSummaryParams[] = []
  const budgets: BudgetApi = {
    list: async () => ({
      revision: 7,
      limits: [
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
    set: async (...args) => {
      sent.push(["set", ...args])
      return { revision: 8 }
    },
    remove: async (...args) => {
      sent.push(["remove", ...args])
      return { revision: 9 }
    },
    usage: async () => ({ rows: [] }) as never,
  }
  const usage = {
    summary: async (params: UsageSummaryParams) => {
      asked.push(params)
      return {
        from: params.from,
        to: params.to,
        asOfMs: 1,
        reconciledThrough: null,
        rows: [],
        total: zero,
        ...answer(params),
      }
    },
  }
  return { budgets, usage, sent, asked }
}

describe("usage gateway", () => {
  it("reads limits in the window's words and leaves out a scope with no id", async () => {
    const { budgets } = client(() => ({}))
    const gateway = usageGateway({
      connected: async () => ({ budgets }),
      newId: () => "id",
    })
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

  it("[USAGE-002|test|names-revision-and-one-request-id] sends each change at the revision given, under an id minted once", async () => {
    const { budgets, sent } = client(() => ({}))
    let minted = 0
    const gateway = usageGateway({
      connected: async () => ({ budgets }),
      newId: () => `id-${(minted += 1)}`,
    })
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
    expect(sent).toEqual([
      ["set", "id-1", 7, { kind: "person", id: "noor" }, "day", 5_000_000],
      ["remove", "id-2", 8, { kind: "organization" }, "month"],
    ])
  })

  it("[USAGE-005|test|rows-as-answered] asks by team, or by person inside one team, and keeps the gateway's numbers", async () => {
    const { budgets, usage, asked } = client((params) => ({
      total: {
        ...zero,
        costMicros: 90,
        chatsCreated: 3,
        issuesCreated: 2,
        issuesClosed: 1,
      },
      rows: [
        {
          ...zero,
          subject: { kind: params.by === "team" ? "team" : "person", id: "a" },
          costMicros: 60,
          chatsCreated: 2,
        },
      ],
      ...(params.by === "team" ? { unattributedMicros: 5, next: "more" } : {}),
    }))
    const gateway = usageGateway({
      connected: async () => ({ budgets, usage }),
      newId: () => "id",
    })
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
    expect(asked).toEqual([
      { ...window, by: "team" },
      { ...window, by: "person", teamId: "design" },
    ])
  })

  it("[USAGE-005|test|bars-per-day] asks one total per day up to today and leaves later days empty", async () => {
    const { budgets, usage, asked } = client((params) => ({
      total: { ...zero, costMicros: Number(params.from.slice(-2)) },
    }))
    const gateway = usageGateway({
      connected: async () => ({ budgets, usage }),
      newId: () => "id",
    })
    const days = ["2026-12-30", "2026-12-31", "2027-01-01"]
    expect(await gateway.days(days, "2026-12-31")).toEqual([
      { day: "2026-12-30", costMicros: 30 },
      { day: "2026-12-31", costMicros: 31 },
      { day: "2027-01-01", costMicros: undefined },
    ])
    expect(asked).toEqual([
      { from: "2026-12-30", to: "2026-12-31", by: "organization" },
      { from: "2026-12-31", to: "2027-01-01", by: "organization" },
    ])
    await gateway.days(["2026-12-30"], "2026-12-31", "design")
    expect(asked.at(-1)).toEqual({
      from: "2026-12-30",
      to: "2026-12-31",
      by: "person",
      teamId: "design",
    })
  })

  it("fails a usage read on a gateway with no summary", async () => {
    const { budgets } = client(() => ({}))
    const gateway = usageGateway({
      connected: async () => ({ budgets }),
      newId: () => "id",
    })
    await expect(
      gateway.summary({ from: "2026-12-01", to: "2027-01-01" }, "team"),
    ).rejects.toBeInstanceOf(UsageUnavailable)
  })
})
