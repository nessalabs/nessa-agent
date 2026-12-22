import { standIn, type StandInPorts } from "../../../cloud/adapters/in-memory/stand-in"
import { CloudRefused } from "../../../cloud/model/refusal"
import { artifactRefKey, type ArtifactRef } from "../../../cloud/model/artifact-ref"
import type { FolderSource } from "../../application/ports"
import type { FolderChange, LibraryFolder } from "../../model/library-folders"
import { sameFolder, type FolderRef } from "../../model/library-place"

export interface FoldersSeed {
  readonly folders: readonly LibraryFolder[]
  readonly holds: readonly { readonly artifact: ArtifactRef; readonly folderId: string }[]
}

export interface InMemoryFolders extends FolderSource {
  readonly folderOf: (artifact: ArtifactRef) => string | undefined
}

export function inMemoryFolders(seed: FoldersSeed, ports: StandInPorts): InMemoryFolders {
  let folders = seed.folders
  let made = 0
  const holds = new Map<string, FolderRef>(
    seed.holds.map(({ artifact, folderId }) => [
      artifactRefKey(artifact),
      { gatewayId: artifact.gatewayId, folderId },
    ]),
  )
  const found = (folder: FolderRef) => {
    const held = folders.find((each) => sameFolder(each, folder))
    if (!held) throw new CloudRefused({ kind: "gone" })
    return held
  }
  const part = standIn<FolderChange>(ports, (change) => {
    switch (change.kind) {
      case "create": {
        made += 1
        const { kind: _, ...home } = change
        folders = [...folders, { ...home, folderId: `made-${made}` }]
        return
      }
      case "rename": {
        const held = found(change.folder)
        folders = folders.map((each) =>
          each === held ? { ...held, name: change.name } : each,
        )
        return
      }
      case "delete": {
        const held = found(change.folder)
        folders = folders.filter((each) => each !== held)
        for (const [key, inside] of holds) if (sameFolder(inside, held)) holds.delete(key)
        return
      }
      case "move": {
        const key = artifactRefKey(change.artifact)
        if (change.to === null) {
          holds.delete(key)
          return
        }
        if (change.to.gatewayId !== change.artifact.gatewayId)
          throw new CloudRefused({ kind: "not_allowed" })
        holds.set(key, found(change.to))
      }
    }
  })
  return {
    folders: () => part.answer(() => folders),
    folderOf: (artifact) => holds.get(artifactRefKey(artifact))?.folderId,
    change: part.change,
    follow: part.follow,
  }
}
