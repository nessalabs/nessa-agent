import { describe, expect, it } from "vitest"
import { GUIDE_STAGES, PERMISSIONS, TAKES_EFFECT } from "../../../host"
import { NEEDED_PERMISSIONS, guideWords, statusWords } from "./permissions"

describe("permission guide words", () => {
  it("asks for no permission until a feature needs one", () => {
    expect(NEEDED_PERMISSIONS).toEqual([])
  })

  it("names Quit & Reopen only for a permission that takes effect after relaunch", () => {
    for (const permission of PERMISSIONS) {
      expect(guideWords(permission, "dropped", "after-relaunch").hint).toContain(
        "Quit & Reopen",
      )
      expect(guideWords(permission, "dropped", "immediately").hint).not.toContain("Quit")
    }
  })

  it("has words for every stage", () => {
    for (const permission of PERMISSIONS)
      for (const stage of GUIDE_STAGES)
        for (const effect of TAKES_EFFECT) {
          const words = guideWords(permission, stage, effect)
          expect(words.title.length).toBeGreaterThan(0)
          expect(words.hint.length).toBeGreaterThan(0)
        }
  })

  it("shows no status off macOS", () => {
    expect(statusWords("not-applicable")).toBe("")
    expect(statusWords("granted")).toBe("Allowed")
  })
})
