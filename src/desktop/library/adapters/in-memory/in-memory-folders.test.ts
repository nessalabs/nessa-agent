import { describe, expect, it } from "vitest"
import { partContract, refusalFrom } from "../../../cloud/testing/part-contract"
import { standInWorld } from "../../../cloud/testing/stand-in-world"
import type { FolderChange } from "../../model/library-folders"
import { inMemoryFolders } from "./in-memory-folders"

const f = { gatewayId: "a", folderId: "f" }
const x = { gatewayId: "a", artifactId: "x" }
const folders = (ports = standInWorld().ports) =>
  inMemoryFolders(
    { folders: [{ ...f, name: "F" }], holds: [{ artifact: x, folderId: "f" }] },
    ports,
  )

partContract<FolderChange>("the folders stand-in", () => {
  const world = standInWorld()
  const part = folders(world.ports)
  return {
    ...world,
    part,
    read: part.folders,
    change: { kind: "create", gatewayId: "a", name: "New folder" },
    other: { kind: "rename", folder: f, name: "Trips" },
    changeElsewhere: () => part.change("elsewhere-1", { kind: "delete", folder: f }),
  }
})

describe("the folders stand-in", () => {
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
          { ...f, name: "F" },
          { ...f, gatewayId: "b", name: "F" },
        ],
        holds: [
          { artifact: x, folderId: "f" },
          { artifact: away, folderId: "f" },
        ],
      },
      standInWorld().ports,
    )
    await part.change("press-1", { kind: "delete", folder: f })
    expect(part.folderOf(x)).toBeUndefined()
    expect(part.folderOf(away)).toBe("f")
  })

  it("[LIBACT-004|test|gone-or-away] refuses a folder that is gone or on another computer", async () => {
    const part = folders()
    const refused = (change: FolderChange) =>
      refusalFrom(part.change(JSON.stringify(change), change))
    const gone = { gatewayId: "a", folderId: "zz" }
    expect(await refused({ kind: "move", artifact: x, to: gone })).toEqual({
      kind: "gone",
    })
    expect(
      await refused({
        kind: "move",
        artifact: { gatewayId: "b", artifactId: "x" },
        to: f,
      }),
    ).toEqual({ kind: "not_allowed" })
  })
})
