import { describe, expect, it } from "vitest"
import { barShares, byCost, type UsageRow } from "./usage-summary"

const row = (id: string, costMicros: number): UsageRow => ({
  subject: { kind: "team", id },
  costMicros,
  chats: 0,
  created: 0,
  closed: 0,
})

describe("usage summary", () => {
  it("[USAGE-005|test|rows-as-answered] sorts rows by cost without changing them", () => {
    const rows = [row("a", 1), row("b", 3), row("c", 2)]
    expect(byCost(rows).map((each) => each.subject)).toEqual([
      { kind: "team", id: "b" },
      { kind: "team", id: "c" },
      { kind: "team", id: "a" },
    ])
    expect(rows[0]).toEqual(row("a", 1))
  })

  it("[USAGE-005|test|bars-per-day] scales bars to the costliest day", () => {
    expect(
      barShares([
        { day: "2026-12-01", costMicros: 50 },
        { day: "2026-12-02", costMicros: 100 },
        { day: "2026-12-03", costMicros: undefined },
      ]),
    ).toEqual([0.5, 1, 0])
    expect(barShares([{ day: "2026-12-01", costMicros: 0 }])).toEqual([0])
  })
})
