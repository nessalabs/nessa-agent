import { describe, expect, it } from "vitest"
import { GUIDE_STAGES, PERMISSIONS } from "../../../host"
import {
  NEEDED_PERMISSIONS,
  guideSentence,
  offeredPermissions,
  permissionName,
  statusWords,
} from "./permissions"

describe("permission guide words", () => {
  it("asks for no permission until a feature needs one", () => {
    expect(NEEDED_PERMISSIONS).toEqual([])
    expect(offeredPermissions({ macos: true, guideTrial: false })).toEqual([])
  })

  it("offers every guided permission only in a guide trial build", () => {
    expect(offeredPermissions({ macos: true, guideTrial: true })).toEqual(PERMISSIONS)
  })

  it("offers nothing off macOS, even in a guide trial build", () => {
    expect(offeredPermissions({ macos: false, guideTrial: true })).toEqual([])
  })

  it("mentions reopening only for a permission that takes effect after relaunch", () => {
    expect(guideSentence("screen-recording", "dropped")).toContain("reopen")
    expect(guideSentence("accessibility", "dropped")).not.toContain("reopen")
  })

  it("has one short sentence for every stage", () => {
    for (const permission of PERMISSIONS)
      for (const stage of GUIDE_STAGES) {
        const sentence = guideSentence(permission, stage)
        expect(sentence.length).toBeGreaterThan(0)
        expect(sentence.length).toBeLessThanOrEqual(40)
      }
  })

  it("names each permission and its granted sentence from the catalog", () => {
    expect(permissionName("screen-recording")).toBe("Screen & System Audio Recording")
    expect(guideSentence("accessibility", "granted")).toBe("Nessa can use Accessibility")
  })

  it("shows no status off macOS", () => {
    expect(statusWords("not-applicable")).toBe("")
    expect(statusWords("granted")).toBe("Allowed")
  })
})
