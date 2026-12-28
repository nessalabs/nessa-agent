import { describe, expect, it } from "vitest"
import { limitHelp, limitWords } from "./limit-words"

const plain = { kind: "limit_reached", limit: "pages" } as const
const noon = new Date(2026, 11, 24, 12, 0).getTime()

describe("what a reached limit says", () => {
  it("[CLOUDUI-015|test|says-what-helps] names time or a higher plan only where it helps", () => {
    expect(limitHelp(plain)).toBeUndefined()
    expect(limitHelp({ ...plain, tierHelps: false, whileNew: false })).toBeUndefined()
    expect(limitHelp({ ...plain, tierHelps: true })).toBe("A higher plan allows more.")
    expect(limitHelp({ ...plain, whileNew: true })).toBe("New accounts start with less.")
    expect(limitHelp({ ...plain, whileNew: true, tierHelps: true })).toBe(
      "New accounts start with less. A higher plan allows more.",
    )
    expect(limitHelp({ ...plain, resetsAt: noon })).toBe(
      "You can go on from Dec\u00a024,\u00a012:00\u00a0PM.",
    )
  })

  it("[CLOUDUI-015|test|says-which-limit] says what is full before what helps", () => {
    expect(limitWords({ ...plain, tierHelps: true })).toBe(
      "You’ve published as many pages as your plan allows. A higher plan allows more.",
    )
    expect(limitWords({ kind: "limit_reached", limit: "account" })).toBe(
      "Your Nessa Cloud account has reached a limit.",
    )
  })
})
