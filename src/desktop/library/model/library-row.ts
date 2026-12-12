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

export function sessionOf(row: Pick<LibraryRow, "gatewayId" | "conversationId">): string {
  return qualifyEntityId(row.gatewayId, row.conversationId)
}

export function rowKey(
  row: Pick<LibraryRow, "gatewayId" | "conversationId" | "artifactId">,
) {
  return `${row.gatewayId}|${row.conversationId}|${row.artifactId}`
}

export function placeOf(
  row: Pick<LibraryRow, "recordedAt" | "recentAt">,
  sort: LibrarySort,
): number {
  return sort === "recent" ? (row.recentAt ?? row.recordedAt) : row.recordedAt
}

export function whenOf(
  row: Pick<LibraryRow, "recordedAt" | "openedAt">,
  sort: LibrarySort,
  now: number,
): string {
  if (sort === "newest") return ago(row.recordedAt, now)
  return row.openedAt !== undefined && row.openedAt >= row.recordedAt
    ? `Opened ${ago(row.openedAt, now)}`
    : `Published ${ago(row.recordedAt, now)}`
}

export function fileOf(row: LibraryRow): FilePart {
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
