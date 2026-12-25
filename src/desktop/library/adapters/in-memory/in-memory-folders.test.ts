import { describe, expect, it } from "vitest"
import { partContract, refusalFrom } from "../../../cloud/testing/part-contract"
import { standInWorld } from "../../../cloud/testing/stand-in-world"
import type { FolderChange } from "../../model/library-folders"
import type { LibraryWireRow } from "../../model/library-row"
import { inMemoryFolders, type FoldersArtifacts } from "./in-memory-folders"

const f = { gatewayId: "a", folderId: "f" }
const x = { gatewayId: "a", artifactId: "x" }
const row: LibraryWireRow = {
  artifactId: "n",
  name: "Untitled.md",
  mediaType: "text/markdown",
  kind: "document",
  size: 1,
  version: 1,
  digest: "d",
  recordedAtMs: 1,
  publisher: "person",
  reach: "own",
  revision: 1,
}
const artifacts = (): FoldersArtifacts => ({
  add: ({ name, channelId }) => ({
    ...row,
    name,
    ...(channelId === undefined ? {} : { channelId }),
  }),
  rename: (_, from) => from === "a.md",
  moved: () => 2,
})
const folders = (ports = standInWorld().ports) =>
  inMemoryFolders(
    {
      folders: [{ ...f, name: "F", reach: "own" }],
      holds: [{ artifact: x, folderId: "f" }],
    },
    ports,
    artifacts(),
  )

partContract<FolderChange>("the folders stand-in", () => {
  const world = standInWorld()
  const part = folders(world.ports)
  return {
    ...world,
    part,
    read: part.folders,
    change: { kind: "create", gatewayId: "a", name: "New folder" },
    other: { kind: "rename", folder: f, from: "F", name: "Trips" },
    changeElsewhere: () => part.change("elsewhere-1", { kind: "delete", folder: f }),
  }
})

describe("the folders stand-in", () => {
  it("[LIBACT-009|test|copy-place-gone] keeps a new copy in a folder it has, and in no other", async () => {
    const part = folders()
    const copy = { gatewayId: "a", artifactId: "copy-1" }
    expect(part.keep(copy, "f")).toMatchObject({ name: "F" })
    expect(part.folderOf(copy)).toBe("f")
    const elsewhere = { gatewayId: "a", artifactId: "copy-2" }
    const lost = Promise.resolve().then(() => part.keep(elsewhere, "gone"))
    expect(await refusalFrom(lost)).toEqual({ kind: "place_gone" })
    expect(part.folderOf(elsewhere)).toBeUndefined()
  })

  it("[LIBACT-004|test|deleted-folder-keeps-its-artifacts] leaves them outside any folder", async () => {
    const part = folders()
    expect(part.folderOf(x)).toBe("f")
    await part.change("press-1", { kind: "delete", folder: f })
    expect(part.folderOf(x)).toBeUndefined()
    expect(await part.folders()).toEqual([])
  })

  it("[LIBACT-004|test|deleted-folder-keeps-its-artifacts] keeps another computer's folder with the same id", async () => {
    const away = { gatewayId: "b", artifactId: "x" }
    const part = inMemoryFolders(
      {
        folders: [
          { ...f, name: "F", reach: "own" },
          { ...f, gatewayId: "b", name: "F", reach: "own" },
        ],
        holds: [
          { artifact: x, folderId: "f" },
          { artifact: away, folderId: "f" },
        ],
      },
      standInWorld().ports,
      artifacts(),
    )
    await part.change("press-1", { kind: "delete", folder: f })
    expect(part.folderOf(x)).toBeUndefined()
    expect(part.folderOf(away)).toBe("f")
  })

  it("[LIBACT-004|test|gone-or-away] refuses a folder that is gone or on another computer", async () => {
    const part = folders()
    const gone = { gatewayId: "a", folderId: "zz" }
    expect(await refusalFrom(part.move("one", { artifact: x, to: gone }))).toEqual({
      kind: "gone",
    })
    const away = { artifact: { gatewayId: "b", artifactId: "x" }, to: f }
    expect(await refusalFrom(part.move("two", away))).toEqual({ kind: "not_allowed" })
  })

  it("[LIBACT-003|test|moved-once] gives a press its first answer again, and the move's change number", async () => {
    const part = folders()
    const out = { artifact: x, to: null }
    expect(await part.move("one", out)).toBe(2)
    await part.move("two", { artifact: x, to: f })
    expect(await part.move("one", out)).toBe(2)
    expect(part.folderOf(x)).toBe("f")
  })

  it("[LIBACT-012|test|new-artifact-where-it-was-made] makes one artifact for one press, in the folder and its project", async () => {
    const part = inMemoryFolders(
      { folders: [{ ...f, name: "F", channelId: "p", reach: "own" }], holds: [] },
      standInWorld().ports,
      artifacts(),
    )
    const wanted = { gatewayId: "a", folderId: "f", name: "Untitled.md" }
    const made = await part.make("press-1", wanted)
    expect(made).toMatchObject({ artifactId: "n", folderId: "f", channelId: "p" })
    expect(await part.make("press-1", wanted)).toEqual(made)
    expect(part.folderOf({ gatewayId: "a", artifactId: "n" })).toBe("f")
  })

  it("[LIBACT-012|test|renamed-since] refuses a new name for an artifact another window renamed", async () => {
    const part = folders()
    const change = { kind: "renameArtifact", artifact: x, name: "b.md" } as const
    await part.change("press-1", { ...change, from: "a.md" })
    expect(
      await refusalFrom(part.change("press-2", { ...change, from: "old.md" })),
    ).toEqual({
      kind: "changed_since",
    })
  })
})
