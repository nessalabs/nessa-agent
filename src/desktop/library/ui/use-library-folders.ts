import { useCallback, useContext, useEffect, useMemo, useRef, useState } from "react"
import { useHeld } from "../../cloud"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import { maySend } from "../../cloud/model/held"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import {
  selectChannels,
  selectReadableGateways,
} from "../../workspace/adapters/store/selectors"
import { DEFAULT_CHANNEL_ID, parseQualifiedId } from "../../workspace/model/gateway-id"
import { channelOnGateway } from "../../workspace/model/project-join"
import type { Channel } from "../../workspace/model/workspace-index"
import { LibraryHost } from "../library-host"
import {
  folderNamed,
  mayHold,
  movedAway,
  movesOf,
  newArtifactName,
  nothingMoved,
  type ArtifactMove,
  type FolderChange,
  type FolderHome,
  type FolderMoves,
  type LibraryFolder,
  type MovedRows,
  type NewArtifact,
} from "../model/library-folders"
import { sameFolder, type FolderRef } from "../model/library-place"
import type { LibraryRow } from "../model/library-row"
import { readFailure, useChangeFailure, useSettled } from "./change-failure"
import type { LibraryFeedView } from "./use-library-feed"
import { useFolderSource, type PlaceControl } from "./library-provider"

export interface LibraryFolders {
  readonly offered: boolean
  readonly keepsFolders: boolean
  readonly all: readonly LibraryFolder[]
  readonly nameOf: (folder: FolderRef | null) => string | undefined
  readonly failed: boolean
  readonly retry: () => void
  readonly pending: LibraryChange | null
  readonly busy: boolean
  readonly moved: MovedRows
  readonly carried: LibraryRow | null
  readonly carry: (row: LibraryRow | null) => void
  readonly mayDrop: (folder: LibraryFolder) => boolean
  readonly mayPlace: (row: LibraryRow, folder: LibraryFolder) => boolean
  readonly movesOf: (row: LibraryRow) => FolderMoves
  readonly move: (row: LibraryRow, to: FolderRef | null) => void
  readonly make: (open: (row: LibraryRow) => void) => void
  readonly renameArtifact: (artifact: ArtifactRef, from: string, name: string) => void
  readonly create: (typed: string | null) => void
  readonly rename: (folder: FolderRef, from: string, name: string) => void
  readonly remove: (folder: LibraryFolder) => void
}

export type LibraryChange =
  | FolderChange
  | ({ readonly kind: "move" } & ArtifactMove)
  | ({ readonly kind: "newArtifact" } & NewArtifact)

const noFolders: readonly LibraryFolder[] = []

const titles: Readonly<Record<LibraryChange["kind"], string>> = {
  create: "Couldn’t make the folder",
  rename: "Couldn’t rename the folder",
  delete: "Couldn’t delete the folder",
  move: "Couldn’t move the artifact",
  renameArtifact: "Couldn’t rename the artifact",
  newArtifact: "Couldn’t make the artifact",
}
export const titleOf = (change: LibraryChange) =>
  change.kind === "create"
    ? `${titles.create} “${change.name}”`
    : change.kind === "rename" || change.kind === "renameArtifact"
      ? `${titles[change.kind]} to “${change.name}”`
      : titles[change.kind]

export function useLibraryFolders(
  { refresh }: LibraryFeedView,
  [place, dispatch]: PlaceControl,
): LibraryFolders {
  const source = useFolderSource()
  const channels = useWorkspaceSelector(selectChannels)
  const gateways = useWorkspaceSelector(selectReadableGateways)
  const [moved, setMoved] = useState(nothingMoved)
  const [carried, carry] = useState<LibraryRow | null>(null)
  const { shown } = useContext(LibraryHost)
  const latest = useRef({ shown, refresh })
  latest.current = { shown, refresh }
  const openMade = useRef<((row: LibraryRow) => void) | null>(null)

  const told = useChangeFailure("library:folders", titleOf)
  const held = useHeld<readonly LibraryFolder[], LibraryChange>("library-folders", {
    read: () => (source ? source.folders() : Promise.resolve(noFolders)),
    ...(source
      ? {
          change: async (requestId, change) => {
            await told(change, async () => {
              if (change.kind === "move") {
                const { kind: _, ...move } = change
                const placed = await source.move(requestId, move)
                setMoved((before) => movedAway(before, move, placed))
              } else if (change.kind === "newArtifact") {
                const { kind: _, ...artifact } = change
                openMade.current?.(await source.make(requestId, artifact))
              } else await source.change(requestId, change)
            })
            latest.current.refresh()
          },
          follow: (changed) =>
            source.follow(() => {
              changed()
              if (latest.current.shown) latest.current.refresh()
            }),
        }
      : {}),
  })
  const { send, reread, dismiss, change } = held

  const settle = useCallback(() => {
    dismiss()
    latest.current.refresh()
  }, [dismiss])
  useSettled(change, settle)

  const read = held.read.kind === "read" ? held.read.value : undefined
  useEffect(() => {
    if (source && read) dispatch({ type: "folders", folders: read })
  }, [source, read, dispatch])

  const all = readFailure(held.read) === "absent" ? noFolders : (read ?? noFolders)
  const home = useMemo(
    () => libraryHome(place.project, gateways, channels),
    [place.project, gateways, channels],
  )
  const pending =
    change.kind === "sending" || change.kind === "confirming" ? change.change : null
  const failure = readFailure(held.read)
  const failed = failure === "failed"
  const busy = !maySend(change)
  const offered =
    source !== undefined && home !== null && failure !== "absent" && read !== undefined
  const keepsFolders = offered && (place.project === null || home.channelId !== undefined)
  const inFolder = place.folder
  return useMemo(
    () => ({
      offered,
      keepsFolders,
      all,
      nameOf: (folder) =>
        folder === null ? undefined : all.find((each) => sameFolder(each, folder))?.name,
      failed,
      retry: reread,
      pending,
      busy,
      moved,
      carried,
      carry,
      mayDrop: (folder) => !busy && carried !== null && mayHold(folder, carried, moved),
      mayPlace: (row, folder) => mayHold(folder, row, moved),
      movesOf: (row) => movesOf(row, all, moved),
      move: (row, to) => {
        const { gatewayId, artifactId } = row
        const project = movesOf(row, all, moved).outOf?.channelId
        send({
          kind: "move",
          artifact: { gatewayId, artifactId },
          to,
          ...(to !== null || project === undefined ? {} : { channelId: project }),
        })
      },
      make: (open) => {
        if (!home) return
        openMade.current = open
        const place = inFolder ?? home
        send({ kind: "newArtifact", ...place, name: newArtifactName })
      },
      renameArtifact: ({ gatewayId, artifactId }, from, name) =>
        void send({
          kind: "renameArtifact",
          artifact: { gatewayId, artifactId },
          from,
          name,
        }),
      create: (typed) => {
        if (home) send(folderNamed(home, typed))
      },
      rename: ({ gatewayId, folderId }, from, name) =>
        void send({ kind: "rename", folder: { gatewayId, folderId }, from, name }),
      remove: ({ gatewayId, folderId }) =>
        void send({ kind: "delete", folder: { gatewayId, folderId } }),
    }),
    [
      offered,
      keepsFolders,
      all,
      failed,
      reread,
      pending,
      busy,
      moved,
      carried,
      send,
      home,
      inFolder,
    ],
  )
}

function libraryHome(
  project: string | null,
  gateways: readonly string[],
  channels: readonly Channel[],
): FolderHome | null {
  if (project === null) {
    const [gatewayId] = gateways
    return gatewayId === undefined ? null : { gatewayId }
  }
  const channel = channels.find((each) => each.id === project)
  if (!channel) return null
  for (const gatewayId of gateways) {
    const placed = channelOnGateway(channel, gatewayId)
    if (placed === undefined) continue
    const { rawId } = parseQualifiedId(placed)
    return rawId === DEFAULT_CHANNEL_ID ? { gatewayId } : { gatewayId, channelId: rawId }
  }
  return null
}

export function pendingOn(
  pending: LibraryChange | null,
  folder: FolderRef,
): FolderChange | null {
  return pending !== null &&
    (pending.kind === "rename" || pending.kind === "delete") &&
    sameFolder(pending.folder, folder)
    ? pending
    : null
}
