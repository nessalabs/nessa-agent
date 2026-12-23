import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useHeld } from "../../cloud"
import { maySend } from "../../cloud/model/held"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import {
  selectChannels,
  selectReadableGateways,
} from "../../workspace/adapters/store/selectors"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { channelOnGateway } from "../../workspace/model/project-join"
import type { Channel } from "../../workspace/model/workspace-index"
import { listingDrawn } from "../model/library-feed"
import {
  folderNamed,
  mayHold,
  movedAway,
  movesOf,
  nothingMoved,
  stillMoved,
  type FolderChange,
  type FolderHome,
  type FolderMoves,
  type LibraryFolder,
  type MovedRows,
} from "../model/library-folders"
import { sameFolder, type FolderRef } from "../model/library-place"
import type { LibraryRow } from "../model/library-row"
import { readFailure, useChangeFailure, useSettled } from "./change-failure"
import type { LibraryFeedView } from "./use-library-feed"
import { useFolderSource, type PlaceControl } from "./library-provider"

export interface LibraryFolders {
  readonly offered: boolean
  readonly all: readonly LibraryFolder[]
  readonly nameOf: (folder: FolderRef | null) => string | undefined
  readonly failed: boolean
  readonly retry: () => void
  readonly pending: FolderChange | null
  readonly busy: boolean
  readonly moved: MovedRows
  readonly carried: LibraryRow | null
  readonly carry: (row: LibraryRow | null) => void
  readonly mayDrop: (folder: LibraryFolder) => boolean
  readonly mayPlace: (row: LibraryRow, folder: LibraryFolder) => boolean
  readonly movesOf: (row: LibraryRow) => FolderMoves
  readonly move: (row: LibraryRow, to: FolderRef | null) => void
  readonly create: (typed: string | null) => void
  readonly rename: (folder: LibraryFolder, name: string) => void
  readonly remove: (folder: LibraryFolder) => void
}

const noFolders: readonly LibraryFolder[] = []

const titles: Readonly<Record<FolderChange["kind"], string>> = {
  create: "Couldn’t make the folder",
  rename: "Couldn’t rename the folder",
  delete: "Couldn’t delete the folder",
  move: "Couldn’t move the artifact",
}
export const titleOf = (change: FolderChange) =>
  change.kind === "create"
    ? `${titles.create} “${change.name}”`
    : change.kind === "rename"
      ? `${titles.rename} to “${change.name}”`
      : titles[change.kind]

export function useLibraryFolders(
  { feed, refresh }: LibraryFeedView,
  [place, dispatch]: PlaceControl,
): LibraryFolders {
  const source = useFolderSource()
  const channels = useWorkspaceSelector(selectChannels)
  const gateways = useWorkspaceSelector(selectReadableGateways)
  const [moved, setMoved] = useState(nothingMoved)
  const [carried, carry] = useState<LibraryRow | null>(null)
  const latest = useRef({ asked: feed.asked, refresh })
  latest.current = { asked: feed.asked, refresh }

  const told = useChangeFailure("library:folders", titleOf)
  const held = useHeld<readonly LibraryFolder[], FolderChange>("library-folders", {
    read: () => (source ? source.folders() : Promise.resolve(noFolders)),
    ...(source
      ? {
          change: async (requestId, change) => {
            await told(change, () => source.change(requestId, change))
            const { asked } = latest.current
            if (change.kind === "move")
              setMoved((before) => movedAway(before, change, asked))
            latest.current.refresh()
          },
          follow: (changed) =>
            source.follow(() => {
              changed()
              latest.current.refresh()
            }),
        }
      : {}),
  })
  const { send, reread, dismiss, change } = held

  const listing = listingDrawn(feed)
  useEffect(() => setMoved((before) => stillMoved(before, listing)), [listing])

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
    () => folderHome(place.project, gateways, channels),
    [place.project, gateways, channels],
  )
  const pending =
    change.kind === "sending" || change.kind === "confirming" ? change.change : null
  const failure = readFailure(held.read)
  const failed = failure === "failed"
  const busy = !maySend(change)
  const offered =
    source !== undefined && home !== null && failure !== "absent" && read !== undefined
  return useMemo(
    () => ({
      offered,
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
      move: ({ gatewayId, artifactId }, to) =>
        void send({ kind: "move", artifact: { gatewayId, artifactId }, to }),
      create: (typed) => {
        if (home) send(folderNamed(home, typed))
      },
      rename: ({ gatewayId, folderId }, name) =>
        void send({ kind: "rename", folder: { gatewayId, folderId }, name }),
      remove: ({ gatewayId, folderId }) =>
        void send({ kind: "delete", folder: { gatewayId, folderId } }),
    }),
    [offered, all, failed, reread, pending, busy, moved, carried, send, home],
  )
}

function folderHome(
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
    if (placed !== undefined)
      return { gatewayId, channelId: parseQualifiedId(placed).rawId }
  }
  return null
}

export function pendingOn(
  pending: FolderChange | null,
  folder: FolderRef,
): FolderChange | null {
  return pending !== null &&
    (pending.kind === "rename" || pending.kind === "delete") &&
    sameFolder(pending.folder, folder)
    ? pending
    : null
}
