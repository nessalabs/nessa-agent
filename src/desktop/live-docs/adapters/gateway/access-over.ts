import { DocErrorCode, NessaDocError } from "@nessa/client"

export function isAccessOver(cause: unknown): boolean {
  if (!(cause instanceof NessaDocError)) return false
  return cause.refusal === DocErrorCode.ArtifactNotFound || cause.code === "forbidden"
}
