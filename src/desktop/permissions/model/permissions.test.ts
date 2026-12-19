import { describe, expect, it } from "vitest"
import { GUIDE_STAGES, PERMISSIONS, TAKES_EFFECT } from "../../../host"
import {
  NEEDED_PERMISSIONS,
  OFFERED_PERMISSIONS,
  guideSentence,
  offeredPermissions,
  permissionName,
  statusWords,
} from "./permissions"

describe("permission guide words", () => {
  it("asks for no permission until a feature needs one", () => {
    expect(NEEDED_PERMISSIONS).toEqual([])
    expect(OFFERED_PERMISSIONS).toEqual([])
  })

  it("offers every guided permission only in a guide trial build", () => {
    expect(offeredPermissions("on")).toEqual(PERMISSIONS)
    expect(offeredPermissions(undefined)).toEqual([])
    expect(offeredPermissions("true")).toEqual([])
  })

  it("mentions reopening only for a permission that takes effect after relaunch", () => {
    for (const permission of PERMISSIONS) {
      expect(guideSentence(permission, "dropped", "after-relaunch")).toContain("reopen")
      expect(guideSentence(permission, "dropped", "immediately")).not.toContain("reopen")
    }
  })

  it("has one short sentence for every stage", () => {
    for (const permission of PERMISSIONS)
      for (const stage of GUIDE_STAGES)
        for (const effect of TAKES_EFFECT) {
          const sentence = guideSentence(permission, stage, effect)
          expect(sentence.length).toBeGreaterThan(0)
          expect(sentence.length).toBeLessThanOrEqual(40)
        }
  })

  it("names each permission and its granted sentence from the catalog", () => {
    expect(permissionName("screen-recording")).toBe("Screen & System Audio Recording")
    expect(guideSentence("accessibility", "granted", "immediately")).toBe(
      "Nessa can use Accessibility",
    )
  })

  it("shows no status off macOS", () => {
    expect(statusWords("not-applicable")).toBe("")
    expect(statusWords("granted")).toBe("Allowed")
  })
})
