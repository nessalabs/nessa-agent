import { describe, expect, it } from "vitest"
import { parseDragFailure, parseGrantStatus, parseGuideView } from "./permission-grant"

const view = {
  attempt: 3,
  permission: "screen-recording",
  takesEffect: "after-relaunch",
  stage: "dragging",
  target: "hot",
  card: { x: 1, y: 2, width: 372, height: 112 },
  targetArea: { x: 10, y: 20, width: 400, height: 500 },
}

describe("permission guide wire", () => {
  it("reads the view the host sends", () => {
    expect(parseGuideView(view)).toEqual(view)
  })

  it("reads a view with no card or target", () => {
    expect(parseGuideView({ ...view, card: null, targetArea: null })).toEqual({
      ...view,
      card: null,
      targetArea: null,
    })
  })

  it("refuses a view with an unknown stage, permission or broken frame", () => {
    expect(parseGuideView({ ...view, stage: "granting" })).toBeNull()
    expect(parseGuideView({ ...view, permission: "camera" })).toBeNull()
    expect(parseGuideView({ ...view, card: { x: 1 } })).toBeNull()
    expect(parseGuideView({ ...view, attempt: 1.5 })).toBeNull()
    expect(parseGuideView(null)).toBeNull()
  })

  it("reads an unknown status as unreadable, never as granted", () => {
    expect(parseGrantStatus("granted")).toBe("granted")
    expect(parseGrantStatus("yes")).toBe("unreadable")
    expect(parseGrantStatus(undefined)).toBe("unreadable")
  })

  it("reads drag refusals by name", () => {
    expect(parseDragFailure("no-app-bundle")).toBe("no-app-bundle")
    expect(parseDragFailure("boom")).toBeNull()
  })
})
