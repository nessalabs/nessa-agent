import type { Applied } from "../domain/model/call.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { NessaSessionUnavailableError } from "./managed-session.js"

export function appliedByCause(cause: unknown): Applied {
  if (cause instanceof NessaRpcError) return cause.applied
  const neverSent =
    cause instanceof NessaRequestTooLargeError ||
    cause instanceof NessaSessionUnavailableError
  return neverSent ? "no" : "unknown"
}
