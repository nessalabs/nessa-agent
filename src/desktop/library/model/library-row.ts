import { ago } from "../../workspace/model/decisions"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import type { FilePart } from "../../workspace/model/transcript"
import type { LibrarySort, LibraryWireRow } from "../../workspace/model/artifact-library"

export type {
  LibraryKind,
  LibraryReach,
  LibraryWireRow,
} from "../../workspace/model/artifact-library"

export interface LibraryRow extends LibraryWireRow {
  readonly gatewayId: string
}

export type LibraryOpened = Pick<
  LibraryRow,
  | "gatewayId"
  | "conversationId"
  | "artifactId"
  | "version"
  | "name"
  | "digest"
  | "mimeType"
  | "size"
>

export function sessionOf(
  row: Pick<LibraryRow, "gatewayId" | "conversationId">,
): string | undefined {
  return row.conversationId === undefined
    ? undefined
    : qualifyEntityId(row.gatewayId, row.conversationId)
}

export function rowKey(row: Pick<LibraryRow, "gatewayId" | "artifactId">) {
  return `${row.gatewayId}|${row.artifactId}`
}

export function placeOf(
  row: Pick<LibraryRow, "recordedAt" | "recentAt">,
  sort: LibrarySort,
): number {
  return sort === "recent" ? (row.recentAt ?? 0) : row.recordedAt
}

export function whenOf(
  row: Pick<LibraryRow, "recordedAt" | "openedAt" | "recentAt">,
  sort: LibrarySort,
  now: number,
): string {
  if (sort === "newest" || row.recentAt === undefined) return ago(row.recordedAt, now)
  return row.openedAt === row.recentAt
    ? `Opened ${ago(row.recentAt, now)}`
    : `Updated ${ago(row.recentAt, now)}`
}

export function fileOf(row: LibraryOpened): FilePart {
  return {
    kind: "file",
    artifactId: row.artifactId,
    version: row.version,
    name: row.name,
    digest: row.digest,
    mimeType: row.mimeType,
    size: row.size,
  }
}
