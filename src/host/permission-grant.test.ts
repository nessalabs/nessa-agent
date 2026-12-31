import { describe, expect, it } from "vitest"
import {
  PERMISSIONS,
  parseDragFailure,
  parseGrantStatus,
  parseGuideView,
  permissionEntry,
  latestViews,
  readPermissionCatalog,
} from "./permission-grant"

const view = {
  attempt: 3,
  permission: "screen-recording",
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

  it("reads every guided permission from the one catalog", () => {
    expect(PERMISSIONS).toEqual([
      "screen-recording",
      "accessibility",
      "microphone",
      "messages",
    ])
    expect(permissionEntry("screen-recording")).toMatchObject({
      takesEffect: "after-relaunch",
      name: "Screen & System Audio Recording",
    })
    expect(permissionEntry("camera")).toBeUndefined()
  })

  it("adds a permission from one catalog entry and refuses a bad one", () => {
    const entry = {
      id: "input-monitoring",
      settingsPane: "Privacy_ListenEvent",
      takesEffect: "immediately",
      probe: "accessibility",
      name: "Input Monitoring",
      granted: "Nessa can see your keys",
    }
    expect(readPermissionCatalog([entry])).toEqual([
      {
        id: "input-monitoring",
        takesEffect: "immediately",
        name: "Input Monitoring",
        granted: "Nessa can see your keys",
      },
    ])
    expect(() => readPermissionCatalog([{ ...entry, name: undefined }])).toThrow()
    expect(() => readPermissionCatalog([entry, entry])).toThrow()
    expect(() => readPermissionCatalog([{ ...entry, takesEffect: "later" }])).toThrow()
  })

  it("hands over only views newer than the last one, whatever order they arrive in", () => {
    const seen: (string | null)[] = []
    const deliver = latestViews((shown) => seen.push(shown?.stage ?? null))
    deliver({ revision: 2, view: { ...view, stage: "dropped", target: "hidden" } })
    deliver({ revision: 1, view })
    deliver({ revision: 2, view })
    deliver({ revision: 3, view: null })
    deliver({ revision: 4, view: { ...view, stage: "granting" } })
    deliver({ view: null })
    expect(seen).toEqual(["dropped", null])
  })
})
