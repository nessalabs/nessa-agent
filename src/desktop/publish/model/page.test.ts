import { describe, expect, it } from "vitest"
import { nameFault, tidyAddressName } from "./page"
import { visitTotal } from "./visits"

describe("a published page", () => {
  it("[CLOUDUI-010|test|address-name] tidies a typed name and says what is wrong with it", () => {
    expect(tidyAddressName("Trip Planner 2!")).toBe("trip-planner-2-")
    expect(tidyAddressName("Trip & food")).toBe("trip-food")
    expect(nameFault("trip-planner-2", 30)).toBeUndefined()
    expect(nameFault("", 30)).toBe("empty")
    expect(nameFault("a".repeat(31), 30)).toBe("too_long")
    for (const name of ["-trip", "trip-", "Trip", "trip.planner", "trip--food"])
      expect(nameFault(name, 30), name).toBe("characters")
  })

  it("[CLOUDUI-010|test|visit-total] adds up the days it is given", () => {
    const days = [5, 3, 2].map((opens, ago) => ({ day: `2026-12-${22 - ago}`, opens }))
    expect(visitTotal(days)).toBe(10)
  })
})
