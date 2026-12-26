import { describe, expect, it } from "vitest"
import {
  belongingOf,
  organizationName,
  placeOf,
  type Belonging,
  type Membership,
} from "./belonging"
import { scopeLabel, settingsCategories } from "./settings-catalogue"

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
        else if (id === "teams" || id === "organization")
          expect(place).toBe(belonging === "alone" ? undefined : "teams")
        else if (id === "people" || id === "usage")
          expect(place).toBe(belonging === "alone" ? "general" : "teams")
        else expect(place).toBe(scope)
      }
  })

  it("[WORKSP-005|property] names the organization only for someone who belongs to one that is not this device", () => {
    for (const belonging of belongings) {
      const known = belonging !== "alone"
      expect(organizationName(belonging, undefined)).toBeUndefined()
      expect(
        organizationName(belonging, {
          isLocal: true,
          activeGateway: { label: "This Mac" },
        }),
      ).toBeUndefined()
      expect(
        organizationName(belonging, { isLocal: false, activeGateway: { label: "Acme" } }),
      ).toBe(known ? "Acme" : undefined)
    }
    expect(
      organizationName("organization", { isLocal: false, activeGateway: undefined }),
    ).toBeUndefined()
    expect(scopeLabel("teams", "Acme")).toBe("Acme")
    expect(scopeLabel("teams", undefined)).toBe("Organization")
    expect(scopeLabel("general", "Acme")).toBe("General")
  })
})
