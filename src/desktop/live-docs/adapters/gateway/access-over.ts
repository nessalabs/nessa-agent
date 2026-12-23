import { DocErrorCode, NessaDocError } from "@nessa/client/internal"

export function isAccessOver(cause: unknown): boolean {
  if (!(cause instanceof NessaDocError)) return false
  return cause.refusal === DocErrorCode.ArtifactNotFound || cause.code === "forbidden"
}
