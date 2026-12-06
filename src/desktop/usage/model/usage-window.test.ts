import { describe, expect, it } from "vitest"
import { dayLabel, daysOf, lastDayOf, usageWindow } from "./usage-window"

const now = Date.UTC(2026, 11, 6, 7, 30)

describe("usage windows", () => {
  it("are UTC days, the end exclusive", () => {
    expect(usageWindow("month", now)).toEqual({ from: "2026-12-01", to: "2027-01-01" })
    expect(usageWindow("lastMonth", now)).toEqual({
      from: "2026-11-01",
      to: "2026-12-01",
    })
    expect(usageWindow("week", now)).toEqual({ from: "2026-11-30", to: "2026-12-07" })
    expect(usageWindow("today", now)).toEqual({ from: "2026-12-06", to: "2026-12-07" })
  })

  it("roll the year in January and hold just before midnight", () => {
    const january = Date.UTC(2027, 0, 1, 0, 0)
    expect(usageWindow("lastMonth", january)).toEqual({
      from: "2026-12-01",
      to: "2027-01-01",
    })
    expect(usageWindow("today", january - 1)).toEqual({
      from: "2026-12-31",
      to: "2027-01-01",
    })
  })

  it("[USAGE-005|test|bars-per-day] list one day per bar", () => {
    expect(daysOf(usageWindow("week", now))).toEqual([
      "2026-11-30",
      "2026-12-01",
      "2026-12-02",
      "2026-12-03",
      "2026-12-04",
      "2026-12-05",
      "2026-12-06",
    ])
    expect(daysOf(usageWindow("month", now))).toHaveLength(31)
    expect(daysOf(usageWindow("lastMonth", now))).toHaveLength(30)
    expect(lastDayOf(usageWindow("month", now))).toBe("2026-12-31")
    expect(dayLabel("2026-12-01")).toBe("Dec 1")
  })
})
