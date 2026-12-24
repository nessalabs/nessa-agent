import { DocErrorCode, refusalCode } from "@nessa/client/internal"

export function isAccessOver(cause: unknown): boolean {
  const code = refusalCode(cause)
  return code === DocErrorCode.ArtifactNotFound || code === "not_allowed"
}
