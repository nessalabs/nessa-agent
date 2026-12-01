import { describe, expect, it } from "vitest"
import { planShare, runTime } from "./run-time"

describe("runTime", () => {
  it("says minutes and seconds under an hour, as the mock does", () => {
    expect(runTime(0)).toBe("0m 00s")
    expect(runTime(196_400)).toBe("3m 16s")
    expect(runTime(3_599_999)).toBe("59m 59s")
  })

  it("says hours and minutes from an hour on", () => {
    expect(runTime(3_600_000)).toBe("1h 00m")
    expect(runTime(7_530_000)).toBe("2h 05m")
  })

  it("never runs backwards past a start the window's clock has not reached", () => {
    expect(runTime(-5_000)).toBe("0m 00s")
  })
})

describe("planShare", () => {
  it("is the finished share of the steps", () => {
    expect(planShare({ completed: 1, total: 4 })).toBe(0.25)
    expect(planShare({ completed: 0, total: 0 })).toBe(0)
  })
})
