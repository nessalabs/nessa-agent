import { describe, expect, it } from "vitest"
import { generalSpaceOf } from "./general-tabs"
import type { ProjectTabs } from "./project-tabs"
import {
  appSpaceOf,
  hasHome,
  homeOf,
  librarySpace,
  mayBecome,
  mayOpen,
  noAppOpenings,
  spaceOf,
  type AppOpening,
  type OpenKind,
} from "./space"

const kinds: readonly OpenKind[] = [
  "tasks",
  "task",
  "chats",
  "artifacts",
  "history",
  "chat",
  "terminal",
  "browser",
  "new",
]
const openings = kinds.filter(
  (kind): kind is AppOpening => kind !== "new" && kind !== "history",
)
const appIds = ["notes", "a/b", "~library", "~general/a", "constructor", "__proto__", "é"]

const opened = (id: string, apps = noAppOpenings) =>
  kinds.filter((kind) => mayOpen(id, kind, apps))

describe("[SPACE-001|property] a Space's home and what opens in it", () => {
  it("gives every kind of Space its home", () => {
    expect(homeOf("desktop")).toBe("lead")
    expect(homeOf(generalSpaceOf("one"))).toBe("none")
    expect(homeOf(librarySpace)).toBe("library")
    expect(homeOf(appSpaceOf("notes"))).toBe("app")
    expect(["desktop", generalSpaceOf("one"), librarySpace].map(hasHome)).toEqual([
      true,
      false,
      true,
    ])
  })

  it("reads an app's id back and keeps every Space's id apart", () => {
    for (const appId of appIds)
      expect(spaceOf(appSpaceOf(appId))).toEqual({ kind: "app", appId })
    const ids = [
      "desktop",
      generalSpaceOf("a"),
      librarySpace,
      ...appIds.map((each) => appSpaceOf(each)),
    ]
    expect(new Set(ids).size).toBe(ids.length)
  })

  it("says which kinds open where", () => {
    expect(opened("desktop")).toEqual(kinds)
    expect(opened(generalSpaceOf("one"))).toEqual(
      kinds.filter((kind) => kind !== "artifacts"),
    )
    expect(opened(librarySpace)).toEqual([
      "artifacts",
      "history",
      "chat",
      "browser",
      "new",
    ])
  })
})

describe("[SPACE-004|property] what an app may open", () => {
  it("opens nothing until an answer names the app, or for an id no app has", () => {
    for (const appId of appIds) expect(opened(appSpaceOf(appId))).toEqual([])
    expect(opened(appSpaceOf("notes"), { other: openings })).toEqual([])
    const every = { "": openings, "%zz": openings }
    for (const id of ["~app/", "~app/%zz", "~app/%0061"])
      expect(opened(id, every)).toEqual([])
  })

  it("opens exactly what each possible answer names, with history and a New tab", () => {
    for (let mask = 0; mask < 1 << openings.length; mask++) {
      const allowed = openings.filter((_, at) => mask & (1 << at))
      const apps = { notes: allowed }
      for (const kind of openings)
        expect(mayOpen(appSpaceOf("notes"), kind, apps)).toBe(allowed.includes(kind))
      expect(mayOpen(appSpaceOf("notes"), "history", apps)).toBe(
        allowed.includes("browser"),
      )
      expect(mayOpen(appSpaceOf("notes"), "new", apps)).toBe(allowed.length > 0)
    }
  })

  it("judges only the tabs that arrive", () => {
    const space = appSpaceOf("notes")
    const page = { kind: "browser", id: "web:1", url: "", title: null } as const
    const terminal = { kind: "terminal", id: "terminal:t", terminalId: "t" } as const
    const held: ProjectTabs = { tabs: [page], front: page.id }
    const none = { notes: [] }
    expect(mayBecome(space, held, { ...held, front: "lead" }, none)).toBe(true)
    expect(mayBecome(space, held, { tabs: [], front: "lead" }, none)).toBe(true)
    expect(mayBecome(space, held, { ...held, tabs: [page, terminal] }, none)).toBe(false)
    expect(
      mayBecome(
        space,
        held,
        { ...held, tabs: [page, terminal] },
        { notes: ["terminal"] },
      ),
    ).toBe(true)
  })
})
