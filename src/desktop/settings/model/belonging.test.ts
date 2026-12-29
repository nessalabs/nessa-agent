import { describe, expect, it } from "vitest"
import { belongingOf, placeOf, type Belonging, type Membership } from "./belonging"
import { settingsCategories, settingsScope } from "./settings-catalogue"

const memberships: readonly (Membership | undefined)[] = [
  undefined,
  "nobody",
  "gateway",
  "provider",
  "withheld",
]
const belongings: readonly Belonging[] = ["alone", "organization", "enterprise"]

describe("what a person belongs to", () => {
  it("[WORKSP-005|property] goes by the gateway's answer, and by the device only until it answers", () => {
    for (const membership of memberships)
      for (const onThisDevice of [true, false])
        for (const inEnterprise of [true, false]) {
          const alone = membership === undefined ? onThisDevice : membership === "nobody"
          expect(belongingOf({ membership, onThisDevice, inEnterprise })).toBe(
            alone ? "alone" : inEnterprise ? "enterprise" : "organization",
          )
        }
  })

  it("[WORKSP-005|property] moves only the pages about other people", () => {
    for (const { id, scope } of settingsCategories)
      for (const belonging of belongings) {
        const place = placeOf(id, belonging)
        if (id === "enterprise")
          expect(place).toBe(belonging === "enterprise" ? "teams" : undefined)
        else if (id === "people" || id === "teams" || id === "organization")
          expect(place).toBe(belonging === "alone" ? undefined : "teams")
        else if (id === "usage")
          expect(place).toBe(belonging === "alone" ? "general" : "teams")
        else expect(place).toBe(scope)
      }
  })

  it("[WORKSP-005|property] calls the tab Team, whichever team it is about", () => {
    expect(settingsScope("teams").label).toBe("Team")
  })
})
