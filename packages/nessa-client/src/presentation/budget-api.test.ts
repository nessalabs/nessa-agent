import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { budgetRefusal, createBudgetApi } from "./budget-api.js"

function recording(reply: unknown) {
  const asked: unknown[] = []
  const api = createBudgetApi({
    request: async (method: string, params: unknown) => {
      asked.push([method, params])
      return reply
    },
  } as never)
  return { api, asked }
}

describe("budgets", () => {
  it("lists the organization's limits", async () => {
    const list = { revision: 3, limits: [] }
    const { api, asked } = recording(list)
    expect(await api.list()).toEqual(list)
    expect(asked).toEqual([["budget.list", {}]])
  })

  it("sends each change with its request id and the revision it was made from", async () => {
    const { api, asked } = recording({ revision: 4 })
    await api.set("set-1", 3, { kind: "team", id: "grp_red" }, "day", 700)
    await api.remove("drop-1", 4, { kind: "organization" }, "month")
    expect(asked).toEqual([
      [
        "budget.set",
        {
          requestId: "set-1",
          revision: 3,
          scope: { kind: "team", id: "grp_red" },
          period: "day",
          limitMicros: 700,
        },
      ],
      [
        "budget.remove",
        {
          requestId: "drop-1",
          revision: 4,
          scope: { kind: "organization" },
          period: "month",
        },
      ],
    ])
  })

  it("pages the usage ledger with the filters it was given", async () => {
    const { api, asked } = recording({ rows: [] })
    await api.usage()
    await api.usage({ groupId: "grp_red", limit: 10, cursor: "7" })
    expect(asked).toEqual([
      ["modelUsage.list", {}],
      ["modelUsage.list", { groupId: "grp_red", limit: 10, cursor: "7" }],
    ])
  })

  it("rejects an answer that is not the declared shape", async () => {
    const { api } = recording({ revision: -1 })
    await expect(
      api.set("set-1", 3, { kind: "organization" }, "day", 1),
    ).rejects.toThrow()
  })

  it("names a known refusal and nothing else", () => {
    expect(budgetRefusal(new NessaRpcError("budget_capacity", "budget_capacity"))).toBe(
      "budget_capacity",
    )
    expect(budgetRefusal(new NessaRpcError("forbidden", "forbidden"))).toBeUndefined()
  })
})
