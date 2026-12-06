import { describe, expect, it } from "vitest"
import { dollars, draftOf, limitDollars, microsOf } from "./cost"

describe("money", () => {
  it("writes cents for spend and whole dollars for a round limit", () => {
    expect(dollars(1_284_200_000)).toBe("$1,284.20")
    expect(dollars(0)).toBe("$0.00")
    expect(limitDollars(2_000_000_000)).toBe("$2,000")
    expect(limitDollars(12_500_000)).toBe("$12.50")
  })

  it("reads a typed amount to cents and nothing finer", () => {
    expect(microsOf("400")).toBe(400_000_000)
    expect(microsOf("$1,000")).toBe(1_000_000_000)
    expect(microsOf(" 12.5 ")).toBe(12_500_000)
    expect(microsOf("0.05")).toBe(50_000)
    expect(microsOf("0")).toBe(0)
    for (const bad of ["", "abc", "1.234", "-5", "1e3", ".", "99999999999999999999"])
      expect(microsOf(bad)).toBeUndefined()
  })

  it("puts a limit back into the field as it would be typed", () => {
    for (const micros of [0, 50_000, 12_500_000, 400_000_000, 1_000_990_000])
      expect(microsOf(draftOf(micros))).toBe(micros)
    expect(draftOf(400_000_000)).toBe("400")
    expect(draftOf(12_500_000)).toBe("12.50")
  })
})
