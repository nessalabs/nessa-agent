import { describe, expect, it } from "vitest"
import {
  fullestOf,
  limitOf,
  reached,
  resetText,
  scopeKey,
  shareText,
  spentShare,
  type CostLimit,
  type LimitScope,
} from "./limits"

const team: LimitScope = { kind: "team", id: "design" }
const limit = (over: Partial<CostLimit>): CostLimit => ({
  scope: team,
  period: "month",
  limitMicros: 400_000_000,
  spentMicros: 212_400_000,
  periodEndMs: Date.UTC(2027, 0, 1),
  ...over,
})

describe("cost limits", () => {
  it("keys a scope by its kind and id", () => {
    expect(scopeKey({ kind: "organization" })).toBe("organization")
    expect(scopeKey(team)).toBe("team:design")
    expect(scopeKey({ kind: "person", id: "design" })).toBe("person:design")
  })

  it("finds a scope's limit for one period", () => {
    const limits = [
      limit({}),
      limit({ period: "day" }),
      limit({ scope: { kind: "organization" } }),
    ]
    expect(limitOf(limits, team, "day")).toBe(limits[1])
    expect(limitOf(limits, { kind: "person", id: "design" }, "month")).toBeUndefined()
  })

  it("[USAGE-003|test|quiet-limit-cell] says a share rounded down, or Reached", () => {
    expect(shareText(limit({}))).toBe("53%")
    expect(shareText(limit({ spentMicros: 399_990_000 }))).toBe("99%")
    expect(shareText(limit({ spentMicros: 400_000_000 }))).toBe("Reached")
    expect(shareText(limit({ limitMicros: 0, spentMicros: 0 }))).toBe("Reached")
    expect(spentShare(limit({ spentMicros: 900_000_000 }))).toBe(1)
    expect(reached(limit({}))).toBe(false)
  })

  it("[USAGE-003|test|quiet-limit-cell] shows the fuller of a day and a month limit", () => {
    const day = limit({ period: "day", limitMicros: 10_000_000, spentMicros: 9_000_000 })
    expect(fullestOf([limit({}), day], team)).toBe(day)
    expect(fullestOf([limit({})], team)?.period).toBe("month")
    expect(fullestOf([], team)).toBeUndefined()
  })

  it("names the reset day in UTC", () => {
    expect(resetText(limit({}))).toBe("resets Jan 1")
  })
})
