import { describe, expect, it } from "vitest"
import {
  isPinned,
  parsePinnedProjects,
  pinned,
  serializePinnedProjects,
  sidebarProjects,
  unpinned,
} from "./pinned-projects"

const all = ["a", "b", "c", "d", "e", "f"]
const rows = all.map((id) => ({ id }))

describe("pinned projects", () => {
  it("shows the first four before anything was pinned", () => {
    expect(sidebarProjects(null, rows, null).map((row) => row.id)).toEqual([
      "a",
      "b",
      "c",
      "d",
    ])
  })

  it("shows only pinned projects and the one in front", () => {
    expect(sidebarProjects(["e"], rows, "b").map((row) => row.id)).toEqual(["b", "e"])
  })

  it("keeps the sidebar order, not the order pins were made", () => {
    expect(sidebarProjects(["f", "a"], rows, null).map((row) => row.id)).toEqual([
      "a",
      "f",
    ])
  })

  it("unpinning from the first-run list keeps the other three", () => {
    expect(unpinned(null, all, "b")).toEqual(["a", "c", "d"])
  })

  it("reads nothing it does not know", () => {
    expect(parsePinnedProjects(null)).toBeNull()
    expect(parsePinnedProjects("{")).toBeNull()
    expect(parsePinnedProjects('{"a":1}')).toBeNull()
    expect(parsePinnedProjects('["a",1,"a",""]')).toEqual(["a"])
  })

  it("pin then unpin leaves a project unpinned, and a round trip keeps the pins, for every pin set", () => {
    const sets = [
      null,
      ...Array.from({ length: 1 << all.length }, (_, mask) =>
        all.filter((_, bit) => mask & (1 << bit)),
      ),
    ]
    for (const pins of sets)
      for (const project of all) {
        const on = pinned(pins, all, project)
        expect(isPinned(on, all, project)).toBe(true)
        const off = unpinned(on, all, project)
        expect(isPinned(off, all, project)).toBe(false)
        expect(off.filter((id) => id !== project)).toEqual(off)
        expect(parsePinnedProjects(serializePinnedProjects(on))).toEqual(on)
      }
  })
})
