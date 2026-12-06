import { describe, expect, it } from "vitest"
import { createUsageApi } from "./usage-api.js"

describe("usage", () => {
  it("asks for one page of the window's summary", async () => {
    const asked: unknown[] = []
    const answer = { from: "2026-12-01", to: "2026-12-02", rows: [] }
    const api = createUsageApi({
      request: async (method: string, params: unknown) => {
        asked.push([method, params])
        return answer
      },
    })
    const params = {
      from: "2026-12-01",
      to: "2026-12-02",
      by: "person" as const,
      teamId: "grp_red",
      cursor: "alice",
    }
    expect(await api.summary(params)).toBe(answer)
    expect(asked).toEqual([["usage.summary", params]])
  })
})
