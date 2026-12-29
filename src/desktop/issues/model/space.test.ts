import { describe, expect, it } from "vitest"
import { generalSpaceOf } from "./general-tabs"
import type { ProjectTabs } from "./project-tabs"
import {
  appSpaceOf,
  hasHome,
  homeOf,
  librarySpace,
  mayBecome,
  keepsChats,
  mayOpen,
  noAppOpenings,
  noAppProjects,
  placeOfProject,
  projectOfPlace,
  spaceOf,
  type AppOpening,
  type AppOpenings,
  type AppPlaces,
  type OpenKind,
} from "./space"

const kinds: readonly OpenKind[] = [
  "tasks",
  "task",
  "chats",
  "artifacts",
  "history",
  "bookmarks",
  "chat",
  "terminal",
  "browser",
  "new",
]
const openings = kinds.filter(
  (kind): kind is AppOpening =>
    kind !== "new" && kind !== "history" && kind !== "bookmarks",
)
const appIds = ["notes", "a/b", "~library", "~general/a", "constructor", "__proto__", "é"]

const answered = (apps: AppOpenings): AppPlaces => ({ apps, appProjects: noAppProjects })

const opened = (id: string, apps = noAppOpenings) =>
  kinds.filter((kind) => mayOpen(id, kind, answered(apps)))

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
      "bookmarks",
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
      const apps = answered({ notes: allowed })
      for (const kind of openings)
        expect(mayOpen(appSpaceOf("notes"), kind, apps)).toBe(allowed.includes(kind))
      for (const list of ["history", "bookmarks"] as const)
        expect(mayOpen(appSpaceOf("notes"), list, apps)).toBe(allowed.includes("browser"))
      expect(mayOpen(appSpaceOf("notes"), "new", apps)).toBe(false)
    }
  })

  it("judges only the tabs that arrive", () => {
    const space = appSpaceOf("notes")
    const page = { kind: "browser", id: "web:1", url: "", title: null } as const
    const terminal = { kind: "terminal", id: "terminal:t", terminalId: "t" } as const
    const held: ProjectTabs = { tabs: [page], front: page.id }
    const none = answered({ notes: [] })
    expect(mayBecome(space, held, { ...held, front: "lead" }, none)).toBe(true)
    expect(mayBecome(space, held, { tabs: [], front: "lead" }, none)).toBe(true)
    expect(mayBecome(space, held, { ...held, tabs: [page, terminal] }, none)).toBe(false)
    expect(
      mayBecome(
        space,
        held,
        { ...held, tabs: [page, terminal] },
        answered({ notes: ["terminal"] }),
      ),
    ).toBe(true)
  })
})

describe("[SPACE-006|unit] an app's own project is its place", () => {
  const places: AppPlaces = {
    apps: noAppOpenings,
    appProjects: [
      { appId: "workflows", project: "ch_1", keepsChats: true },
      { appId: "calm", project: "ch_2", keepsChats: false },
    ],
  }
  const workflows = appSpaceOf("workflows")

  it("reads an app's project as its place, and back", () => {
    const { appProjects } = places
    expect(placeOfProject("ch_1", appProjects)).toBe(workflows)
    expect(placeOfProject("desktop", appProjects)).toBe("desktop")
    expect(projectOfPlace(workflows, appProjects)).toBe("ch_1")
    expect(projectOfPlace("desktop", appProjects)).toBe("desktop")
    for (const id of [appSpaceOf("notes"), librarySpace, generalSpaceOf("one")])
      expect(projectOfPlace(id, appProjects)).toBe(null)
  })

  it("lets a person open everything but tasks in an app that keeps chats", () => {
    expect(kinds.filter((kind) => mayOpen(workflows, kind, places))).toEqual(
      kinds.filter((kind) => kind !== "tasks" && kind !== "task"),
    )
  })

  it("leaves an app without chats to what it was allowed", () => {
    const calm = appSpaceOf("calm")
    expect(keepsChats(calm, places.appProjects)).toBe(false)
    expect(kinds.filter((kind) => mayOpen(calm, kind, places))).toEqual([])
  })
})
