import { describe, expect, it } from "vitest"
import { nameFault, tidyAddressName } from "./page"
import { builders, type PagePerson } from "./people"
import { visitTotal } from "./visits"

const person = (more: Partial<PagePerson>): PagePerson => ({
  personId: "maya",
  name: "Maya",
  role: "edit",
  state: "joined",
  here: false,
  change: 1,
  ...more,
})

describe("a published page", () => {
  it("[CLOUDUI-010|test|address-name] tidies a typed name and says what is wrong with it", () => {
    expect(tidyAddressName("Trip Planner 2!")).toBe("trip-planner-2-")
    expect(nameFault("trip-planner-2", 30)).toBeUndefined()
    expect(nameFault("", 30)).toBe("empty")
    expect(nameFault("a".repeat(31), 30)).toBe("too_long")
    for (const name of ["-trip", "trip-", "Trip", "trip.planner"])
      expect(nameFault(name, 30), name).toBe("characters")
  })

  it("[CLOUDUI-010|test|builders] names the owner and those who build", () => {
    const all = [person({ role: "owner" }), person({ role: "build" }), person({})]
    expect(builders(all)).toEqual(all.slice(0, 2))
  })

  it("[CLOUDUI-010|test|visit-span] counts the newest days asked for", () => {
    const newestFirst = [5, 3, 2].map((opens, ago) => ({
      day: `2026-12-${22 - ago}`,
      opens,
    }))
    expect(visitTotal({ newestFirst }, 2)).toBe(8)
    expect(visitTotal({ newestFirst }, 30)).toBe(10)
  })
})
