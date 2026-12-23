import { expect, it } from "vitest"
import type { Channel } from "../../workspace/model/workspace-index"
import { copyPlaces, placeOpen } from "./copy-places"
import type { LibraryFolder } from "./library-folders"
import { libraryStart, projectPlace } from "./library-place"

const channel = (id: string, name: string): Channel => ({
  id,
  name,
  sectionId: "",
  private: false,
  topic: "",
})
const channels: readonly Channel[] = [
  channel("gateway-conversations", "Conversations"),
  channel("trips", "Trips"),
  channel("gw:box:far", "Far"),
  {
    ...channel("both", "Both"),
    places: { home: "gw:box:both", on: { local: "both", box: "gw:box:both" } },
  },
]
const folder = (
  gatewayId: string,
  folderId: string,
  channelId?: string,
): LibraryFolder => ({
  gatewayId,
  folderId,
  name: folderId.toUpperCase(),
  reach: "own",
  ...(channelId === undefined ? {} : { channelId }),
})
const folders = [
  folder("local", "lisbon", "trips"),
  folder("local", "team"),
  folder("local", "old", "archived"),
  folder("box", "away"),
]
const choices = copyPlaces(folders, channels, "local")

it("[LIBACT-009|test|places-to-copy-to] lists this computer's folders and projects, each folder after its project", () => {
  expect(choices.map(({ label, section, place }) => [section, label, place])).toEqual([
    [undefined, "Library", {}],
    ["Folders", "TEAM", { folderId: "team" }],
    ["Folders", "OLD", { folderId: "old" }],
    ["Projects", "Trips", { channelId: "trips" }],
    ["Projects", "Trips › LISBON", { folderId: "lisbon" }],
    ["Projects", "Both", { channelId: "both" }],
  ])
  expect(new Set(choices.map(({ id }) => id)).size).toBe(choices.length)
})

it("[LIBACT-009|test|places-to-copy-to] starts on the place that is open, and on none of another computer", () => {
  const startOf = (place: Parameters<typeof placeOpen>[0]) =>
    placeOpen(place, choices, channels, "local")?.label
  const inFolder = (gatewayId: string, folderId: string) => ({
    ...libraryStart,
    folder: { gatewayId, folderId },
  })
  expect(startOf(libraryStart)).toBe("Library")
  expect(startOf(projectPlace("trips"))).toBe("Trips")
  expect(startOf(projectPlace("both"))).toBe("Both")
  expect(startOf(projectPlace("gateway-conversations"))).toBe("Library")
  expect(startOf(projectPlace("gw:box:far"))).toBeUndefined()
  expect(startOf(inFolder("local", "lisbon"))).toBe("Trips › LISBON")
  expect(startOf(inFolder("box", "team"))).toBeUndefined()
})
