import { qualifyEntityId } from "../../workspace/model/gateway-id"
import type { FilePart } from "../../workspace/model/transcript"
import type { LibraryWireRow } from "../../workspace/model/artifact-library"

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
