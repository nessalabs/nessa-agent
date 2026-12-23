import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"

export const outageEndings = [
  "internal_error",
  "unavailable",
  "unconfirmed",
  "timeout",
  "unreachable",
] as const

export function failedRun(cause: unknown): string | undefined {
  if (cause instanceof RetryableConnectError) return cause.runId
  return cause instanceof NessaRpcError &&
    outageEndings.some((ending) => cause.code.endsWith(ending))
    ? cause.runId
    : undefined
}
