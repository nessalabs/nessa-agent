import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  browsingProjects,
  libraryStart,
  projectPlace,
  sameFolder,
  showsFolders,
  stepLibraryPlace,
  type FolderRef,
  type LibraryPlace,
  type LibraryPlaceEvent,
} from "./library-place"

const folder = (folderId: string) => ({ gatewayId: "a", folderId, name: folderId })
const f = folder("f")
const g = folder("g")

interface World {
  readonly place: LibraryPlace
  readonly read: readonly FolderRef[]
  readonly lastRead: boolean
}

const plan = { gatewayId: "a", artifactId: "p", name: "plan.md" }

const events: readonly LibraryPlaceEvent[] = [
  { type: "tab", tab: "recents" },
  { type: "tab", tab: "artifacts" },
  { type: "tab", tab: "projects" },
  { type: "project", project: "p" },
  { type: "folder", folder: f },
  { type: "folder", folder: g },
  { type: "up" },
  { type: "top" },
  { type: "where", where: "published" },
  { type: "newFolder" },
  { type: "renameFolder", folder: f },
  { type: "renameArtifact", artifact: plan },
  { type: "named" },
  { type: "folders", folders: [f, g] },
  { type: "folders", folders: [g] },
  { type: "openAt", where: "synced" },
  { type: "openAt", tab: "artifacts", project: "p", folder: f },
]

type Step = typeof stepLibraryPlace

const invariants = [
  {
    name: "an open folder is one the last read holds",
    check: ({ place, read, lastRead }: World) =>
      !lastRead ||
      place.folder === null ||
      read.some((each) => sameFolder(each, place.folder)),
  },
  {
    name: "a folder is named only where folders are drawn",
    check: ({ place }: World) =>
      place.naming === null || place.naming.kind === "artifact" || showsFolders(place),
  },
  {
    name: "a folder opens only from where it is drawn",
    check: ({ place }: World) =>
      place.folder === null || place.project !== null || place.tab === "artifacts",
  },
  {
    name: "the project list has no folder open",
    check: ({ place }: World) => !browsingProjects(place) || place.folder === null,
  },
]

const check = (step: Step) =>
  checkReachable<World, LibraryPlaceEvent>({
    initial: { place: libraryStart, read: [], lastRead: false },
    actions: events,
    step: ({ place, read, lastRead }, event) => ({
      place: step(place, event),
      read: event.type === "folders" ? event.folders : read,
      lastRead:
        event.type === "folders" ||
        (lastRead && event.type !== "folder" && event.type !== "openAt"),
    }),
    invariants,
  })

describe("where the Library is", () => {
  it("[LIBACT-001|test|every-place] keeps its rules in every order of events", () => {
    const result = check(stepLibraryPlace)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(100)
  })

  it("[LIBACT-001|test|lost-folder-is-caught] fails when a deleted folder stays open", () => {
    const deaf: Step = (place, event) =>
      event.type === "folders" ? place : stepLibraryPlace(place, event)
    expect(check(deaf).violation?.invariant).toBe(
      "an open folder is one the last read holds",
    )
  })

  it("[LIBACT-001|test|naming-elsewhere-is-caught] fails when naming outlives the tab", () => {
    const sticky: Step = (place, event) => {
      const next = stepLibraryPlace(place, event)
      return event.type === "tab" ? { ...next, naming: place.naming } : next
    }
    expect(check(sticky).violation?.invariant).toBe(
      "a folder is named only where folders are drawn",
    )
  })

  it("[LIBACT-012|test|moved-while-naming] keeps the dialog and the name it was opened on when the folders are read again", () => {
    const naming = stepLibraryPlace(libraryStart, {
      type: "renameArtifact",
      artifact: plan,
    })
    const after = stepLibraryPlace(naming, { type: "folders", folders: [f] })
    expect(after.naming).toEqual({
      kind: "artifact",
      artifact: { gatewayId: "a", artifactId: "p" },
      from: "plan.md",
    })
  })

  it("[LIBACT-001|test|new-folder-from-anywhere] goes where the new folder will be drawn", () => {
    expect(stepLibraryPlace(libraryStart, { type: "newFolder" })).toMatchObject({
      tab: "artifacts",
      naming: { kind: "new" },
    })
    expect(stepLibraryPlace(projectPlace("p"), { type: "newFolder" })).toMatchObject({
      project: "p",
      naming: { kind: "new" },
    })
  })

  it("[LIBACT-008|test|open-filtered] opens on Artifacts with the filter asked for", () => {
    const deep = stepLibraryPlace(projectPlace("p"), { type: "folder", folder: f })
    expect(stepLibraryPlace(deep, { type: "openAt", where: "published" })).toEqual({
      ...libraryStart,
      tab: "artifacts",
      where: "published",
    })
  })

  it("[LIBACT-010|test|back-where-it-was] comes back from a page's settings to the same project and folder", () => {
    const { naming: _, ...was } = stepLibraryPlace(projectPlace("p"), {
      type: "folder",
      folder: f,
    })
    expect(stepLibraryPlace(libraryStart, { type: "openAt", ...was })).toEqual({
      ...was,
      naming: null,
    })
  })
})
