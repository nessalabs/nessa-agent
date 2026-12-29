import { describe, expect, it } from "vitest"
import {
  back,
  besideRow,
  canGoBack,
  canGoForward,
  chosenFolder,
  forward,
  freshName,
  goTo,
  lastName,
  openFrom,
  outward,
  pathTo,
  shortenedPath,
  stepsOf,
  pickIn,
  selectedIn,
  shownFolder,
  spotOf,
  trailFrom,
  typedPath,
  visit,
  type FolderEntry,
  type FolderTrail,
} from "./folder-view"

const entry = (path: string, folder = true): FolderEntry => ({
  name: lastName(path),
  path,
  folder,
  repository: false,
})
const start = trailFrom("local", "/home")
const columns = (trail: FolderTrail) => spotOf(trail).columns

describe("the folder window's trail", () => {
  it("opens folders in columns, and a folder in an earlier column closes the later ones", () => {
    const deep = openFrom(
      openFrom(start, "/home", entry("/home/a")),
      "/home/a",
      entry("/home/a/b"),
    )
    expect(columns(deep)).toEqual(["/home", "/home/a", "/home/a/b"])
    expect(columns(openFrom(deep, "/home", entry("/home/c")))).toEqual([
      "/home",
      "/home/c",
    ])
  })

  it("chooses the picked folder, else the one shown", () => {
    expect(chosenFolder(spotOf(start))).toBe("/home")
    const picked = pickIn(start, "/home", entry("/home/a"))
    expect(shownFolder(spotOf(picked))).toBe("/home")
    expect(chosenFolder(spotOf(picked))).toBe("/home/a")
  })

  it("never opens or picks a file", () => {
    expect(openFrom(start, "/home", entry("/home/x.md", false))).toBe(start)
    expect(pickIn(start, "/home", entry("/home/x.md", false))).toBe(start)
  })

  it("goes back and forward, over computers too, and a new step drops what was ahead", () => {
    const there = visit(openFrom(start, "/home", entry("/home/a")), "boat", "/home/nessa")
    const returned = back(there)
    expect(columns(returned)).toEqual(["/home", "/home/a"])
    expect(spotOf(forward(returned)).machineId).toBe("boat")
    const elsewhere = visit(returned, "local", "/tmp")
    expect(canGoForward(elsewhere)).toBe(false)
    expect(columns(back(elsewhere))).toEqual(["/home", "/home/a"])
    expect(canGoBack(start)).toBe(false)
    expect(back(start)).toBe(start)
  })

  it("keeps no step for going where it already is", () => {
    expect(visit(start, "local", "/home")).toBe(start)
    expect(goTo(start, "/home")).toBe(start)
  })

  it("walks outward to the folder above, with where it came from picked", () => {
    const up = outward(start)
    expect(spotOf(up)).toEqual({ machineId: "local", columns: ["/"], pick: "/home" })
    const opened = openFrom(start, "/home", entry("/home/a"))
    expect(columns(outward(opened))).toEqual(["/home"])
    const root = trailFrom("local", "/")
    expect(outward(root)).toBe(root)
    expect(pathTo(spotOf(opened)).map(({ path }) => path)).toEqual([
      "/",
      "/home",
      "/home/a",
    ])
  })

  it("says which row is chosen in columns and in a single list", () => {
    expect(selectedIn(spotOf(start), true)).toEqual({ parent: "/home", path: null })
    const opened = spotOf(openFrom(start, "/home", entry("/home/a")))
    expect(selectedIn(opened, true)).toEqual({ parent: "/home", path: "/home/a" })
    expect(selectedIn(opened, false)).toEqual({ parent: "/home/a", path: null })
  })
})

describe("rows and names", () => {
  it("moves between folders and passes over files", () => {
    const rows = [entry("/a"), entry("/b.md", false), entry("/c")]
    expect(besideRow(rows, "/a", "down")?.path).toBe("/c")
    expect(besideRow(rows, "/c", "up")?.path).toBe("/a")
    expect(besideRow(rows, "/c", "down")).toBeUndefined()
    expect(besideRow(rows, null, "down")?.path).toBe("/a")
  })

  it("names a new folder so that it takes nobody's name, whatever the case", () => {
    expect(freshName([])).toBe("New folder")
    expect(freshName([entry("/New Folder"), entry("/new folder 2")])).toBe("New folder 3")
  })

  it("reads the last name of a path on any system", () => {
    expect(lastName("/home/a")).toBe("a")
    expect(lastName("C:\\code\\app")).toBe("app")
    expect(lastName("/")).toBe("/")
  })

  it("names every folder on the way, on a computer of either kind", () => {
    const paths = (path: string) => stepsOf(path).map((step) => step.path)
    expect(paths("/")).toEqual(["/"])
    expect(paths("/a/b")).toEqual(["/", "/a", "/a/b"])
    expect(paths("C:\\")).toEqual(["C:\\"])
    expect(paths("C:\\Users\\ada")).toEqual(["C:\\", "C:\\Users", "C:\\Users\\ada"])
    const deep = stepsOf("/a/b/c/d/e/f")
    expect(shortenedPath(deep).map((step) => step?.name ?? "…")).toEqual([
      "/",
      "…",
      "c",
      "d",
      "e",
      "f",
    ])
    expect(shortenedPath(stepsOf("/a/b"))).toEqual(stepsOf("/a/b"))
  })
})

describe("a typed path", () => {
  it.each([
    ["  /srv/data/ ", "/srv/data"],
    ["/", "/"],
    ["C:\\", "C:\\"],
    ["C:\\work\\", "C:\\work"],
    ["~", "/home/me"],
    ["~/code", "/home/me/code"],
    ["~other/code", "~other/code"],
    ["'/srv/my data'", "/srv/my data"],
    ["   ", null],
  ])("[APPPICK-008|unit|reads-a-path] reads %j as %j", (text, path) => {
    expect(typedPath(text, "/home/me")).toBe(path)
  })
})
