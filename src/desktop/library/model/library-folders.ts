import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { Channel } from "../../workspace/model/workspace-index"
import { everything, projectOf, type LibraryQuestion } from "./library-ask"
import {
  sameFolder,
  showsFolders,
  type FolderRef,
  type LibraryPlace,
} from "./library-place"
import type { LibraryRow } from "./library-row"

export interface LibraryFolder extends FolderRef {
  readonly name: string
  readonly channelId?: string
  readonly reach: "own" | "group"
}

export type FolderChange =
  | {
      readonly kind: "create"
      readonly gatewayId: string
      readonly channelId?: string
      readonly name: string
    }
  | {
      readonly kind: "rename"
      readonly folder: FolderRef
      readonly from: string
      readonly name: string
    }
  | { readonly kind: "delete"; readonly folder: FolderRef }
  | {
      readonly kind: "renameArtifact"
      readonly artifact: ArtifactRef
      readonly from: string
      readonly name: string
    }

export interface ArtifactMove {
  readonly artifact: ArtifactRef
  readonly to: FolderRef | null
  readonly channelId?: string
}

export interface NewArtifact {
  readonly gatewayId: string
  readonly channelId?: string
  readonly folderId?: string
  readonly name: string
}

export const newFolderName = "New folder"
export const newArtifactName = "Untitled.md"

export function folderKey(folder: FolderRef): string {
  return `${folder.gatewayId}|${folder.folderId}`
}

type Placed = Pick<LibraryRow, "gatewayId" | "artifactId" | "folderId" | "revision">

export interface MovedRow {
  readonly folderId: string | null
  readonly change: number
}

export type MovedRows = ReadonlyMap<string, MovedRow>

export const nothingMoved: MovedRows = new Map()

export function movedAway(
  moved: MovedRows,
  { artifact, to }: Pick<ArtifactMove, "artifact" | "to">,
  change: number,
): MovedRows {
  const key = artifactRefKey(artifact)
  const known = moved.get(key)
  if (known !== undefined && known.change > change) return moved
  return new Map(moved).set(key, { folderId: to?.folderId ?? null, change })
}

export function folderIdOf(row: Placed, moved: MovedRows): string | null {
  const now = moved.get(artifactRefKey(row))
  return now === undefined || row.revision >= now.change
    ? (row.folderId ?? null)
    : now.folderId
}

export function narrowed(question: LibraryQuestion, place: LibraryPlace): boolean {
  return (
    place.where !== "any" ||
    question.query.trim() !== "" ||
    question.type !== everything.type ||
    question.from !== everything.from ||
    question.app !== everything.app
  )
}

export function foldersShown(
  folders: readonly LibraryFolder[],
  place: LibraryPlace,
  question: LibraryQuestion,
  channels: readonly Channel[],
): readonly LibraryFolder[] {
  if (!showsFolders(place)) return []
  const words = question.query.trim().toLocaleLowerCase()
  if (narrowed({ ...question, query: "" }, place)) return []
  return folders.filter(
    (folder) =>
      (projectOf(folder, channels)?.id ?? null) === place.project &&
      folder.name.toLocaleLowerCase().includes(words),
  )
}

export function rowsShown<R extends Placed>(
  rows: readonly R[],
  tiles: readonly LibraryFolder[],
  place: LibraryPlace,
  question: LibraryQuestion,
  moved: MovedRows,
): readonly R[] {
  const { folder } = place
  if (folder !== null)
    return rows.filter(
      (row) =>
        row.gatewayId === folder.gatewayId && folderIdOf(row, moved) === folder.folderId,
    )
  if (tiles.length === 0 || narrowed(question, place)) return rows
  const inTiles = new Set(tiles.map(folderKey))
  return rows.filter((row) => {
    const folderId = folderIdOf(row, moved)
    return (
      folderId === null || !inTiles.has(folderKey({ gatewayId: row.gatewayId, folderId }))
    )
  })
}

export function mayHold(
  folder: LibraryFolder,
  row: Placed & Pick<LibraryRow, "channelId" | "reach">,
  moved: MovedRows,
): boolean {
  return (
    row.reach === folder.reach &&
    folder.gatewayId === row.gatewayId &&
    (folder.channelId === undefined || folder.channelId === row.channelId) &&
    folderIdOf(row, moved) !== folder.folderId
  )
}

export interface FolderMoves {
  readonly to: readonly LibraryFolder[]
  readonly outOf: LibraryFolder | null
}

export function movesOf(
  row: Placed & Pick<LibraryRow, "channelId" | "reach">,
  folders: readonly LibraryFolder[],
  moved: MovedRows,
): FolderMoves {
  const inside = folderIdOf(row, moved)
  return {
    to: folders.filter((folder) => mayHold(folder, row, moved)),
    outOf:
      inside === null || row.reach === "share"
        ? null
        : (folders.find((folder) =>
            sameFolder(folder, { gatewayId: row.gatewayId, folderId: inside }),
          ) ?? null),
  }
}

export interface FolderHome {
  readonly gatewayId: string
  readonly channelId?: string
}

export function folderNamed(home: FolderHome, typed: string | null): FolderChange {
  return { kind: "create", ...home, name: typed ?? newFolderName }
}
