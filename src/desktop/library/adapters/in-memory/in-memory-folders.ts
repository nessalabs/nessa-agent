import { standIn, type StandInPorts } from "../../../cloud/adapters/in-memory/stand-in"
import { CloudRefused } from "../../../cloud/model/refusal"
import { artifactRefKey, type ArtifactRef } from "../../../cloud/model/artifact-ref"
import type { FolderSource } from "../../application/ports"
import type {
  ArtifactMove,
  FolderChange,
  LibraryFolder,
  NewArtifact,
} from "../../model/library-folders"
import { sameFolder, type FolderRef } from "../../model/library-place"
import type { LibraryWireRow } from "../../model/library-row"

export interface FoldersSeed {
  readonly folders: readonly LibraryFolder[]
  readonly holds: readonly { readonly artifact: ArtifactRef; readonly folderId: string }[]
}

export interface FoldersArtifacts {
  add(artifact: Omit<NewArtifact, "folderId">): LibraryWireRow
  rename(artifact: ArtifactRef, from: string, name: string): boolean
  moved(artifact: ArtifactRef): number
}

export interface InMemoryFolders extends FolderSource {
  readonly folderOf: (artifact: ArtifactRef) => string | undefined
  readonly keep: (artifact: ArtifactRef, folderId: string) => LibraryFolder
}

export function inMemoryFolders(
  seed: FoldersSeed,
  ports: StandInPorts,
  artifacts: FoldersArtifacts,
): InMemoryFolders {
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
        folders = [...folders, { ...home, folderId: `made-${made}`, reach: "own" }]
        return
      }
      case "rename": {
        const held = found(change.folder)
        if (held.name !== change.from) throw new CloudRefused({ kind: "changed_since" })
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
      case "renameArtifact":
        if (!artifacts.rename(change.artifact, change.from, change.name))
          throw new CloudRefused({ kind: "changed_since" })
    }
  })
  return {
    folders: () => part.answer(() => folders),
    folderOf: (artifact) => holds.get(artifactRefKey(artifact))?.folderId,
    keep: (artifact, folderId) => {
      const { gatewayId } = artifact
      const inside = folders.find((each) => sameFolder(each, { gatewayId, folderId }))
      if (!inside) throw new CloudRefused({ kind: "place_gone" })
      holds.set(artifactRefKey(artifact), inside)
      return inside
    },
    move: (requestId, move: ArtifactMove) =>
      part.once(requestId, move, () => {
        const { artifact, to } = move
        if (to !== null && to.gatewayId !== artifact.gatewayId)
          throw new CloudRefused({ kind: "not_allowed" })
        const key = artifactRefKey(artifact)
        if (to === null) holds.delete(key)
        else holds.set(key, found(to))
        return artifacts.moved(artifact)
      }),
    make: (requestId, artifact) =>
      part.once(requestId, artifact, () => {
        const { folderId, ...home } = artifact
        const { gatewayId } = home
        const inside = folderId === undefined ? undefined : found({ gatewayId, folderId })
        const channelId = inside === undefined ? home.channelId : inside.channelId
        const row = artifacts.add({
          gatewayId,
          name: home.name,
          ...(channelId === undefined ? {} : { channelId }),
        })
        if (inside) holds.set(artifactRefKey({ gatewayId, ...row }), inside)
        return {
          ...row,
          gatewayId,
          ...(folderId === undefined ? {} : { folderId }),
        }
      }),
    change: part.change,
    follow: part.follow,
  }
}
