import { describe, expect, it } from "vitest"
import {
  placesActions,
  placesReducer,
  projectMovedBefore,
  tabsMovedBetween,
} from "./places-slice"

const start = () => {
  let state = placesReducer(undefined, { type: "init" })
  for (const project of ["~general/a", "~general/b", "desk"]) {
    state = placesReducer(state, placesActions.projectShown({ project, draftId: "d" }))
    state = placesReducer(state, placesActions.newTabAdded({ project }))
  }
  return state
}

describe("moving tabs between places", () => {
  it("merges a whole space into a project and shows it there", () => {
    const state = start()
    const moving = state.projects["~general/a"]?.tabs.map((tab) => tab.id) ?? []
    const after = tabsMovedBetween(state, "~general/a", "desk", moving)
    expect(after.projects["~general/a"]?.tabs).toEqual([])
    expect(after.projects.desk?.tabs.map((tab) => tab.id)).toEqual([
      ...(state.projects.desk?.tabs.map((tab) => tab.id) ?? []),
      ...moving,
    ])
    expect(after.projects.desk?.front).toBe(moving[0])
    expect(after.shown).toEqual({ kind: "project", project: "desk" })
  })

  it("leaves the state alone when nothing moves", () => {
    const state = start()
    expect(tabsMovedBetween(state, "desk", "desk", ["x"])).toBe(state)
    expect(tabsMovedBetween(state, "desk", "~general/c", ["missing"])).toBe(state)
  })

  it("reorders spaces before another or to the end", () => {
    const state = start()
    expect(
      Object.keys(projectMovedBefore(state, "~general/b", "~general/a").projects),
    ).toEqual(["~general/b", "~general/a", "desk"])
    expect(Object.keys(projectMovedBefore(state, "~general/a", null).projects)).toEqual([
      "~general/b",
      "desk",
      "~general/a",
    ])
  })
})
