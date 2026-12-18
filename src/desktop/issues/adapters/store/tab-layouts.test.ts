import { describe, expect, it } from "vitest"
import { followLayouts } from "./project-tabs-root"

const layout = (item: string) => ({
  columns: [{ key: 0, share: 1, panes: [{ key: 1, item, share: 1 }] }],
  focused: 1,
  nextKey: 2,
})

describe("split layouts follow their tab", () => {
  it("keeps each project's layout under its own key, even for tabs with the same id", () => {
    const layouts = { "a/chats": layout("s:1"), "b/chats": layout("s:2") }
    const keys = new Set(["a/lead", "a/chats", "b/lead", "b/chats"])
    expect(followLayouts(layouts, keys, keys)).toBe(layouts)
  })

  it("moves a layout with a tab that moved to another place", () => {
    const layouts = { "a/web:1": layout("s:1") }
    const was = new Set(["a/lead", "a/web:1", "b/lead"])
    const now = new Set(["a/lead", "b/lead", "b/web:1"])
    expect(followLayouts(layouts, was, now)).toEqual({ "b/web:1": layout("s:1") })
  })

  it("lets go of a closed tab's layout, and keeps the lead's", () => {
    const layouts = { "a/chat:1": layout("s:1"), "a/lead": layout("s:2") }
    const was = new Set(["a/lead", "a/chat:1"])
    const now = new Set(["a/lead"])
    expect(followLayouts(layouts, was, now)).toEqual({ "a/lead": layout("s:2") })
  })
})
