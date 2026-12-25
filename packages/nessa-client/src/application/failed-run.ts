import { RetryableConnectError } from "../ports/retryable-connect-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { CallFailed, Refusal } from "./call-errors.js"

export const outageEndings = [
  "internal_error",
  "unavailable",
  "unconfirmed",
  "timeout",
  "unreachable",
  "busy",
  "unrecorded",
] as const

export function failedRun(error: unknown): string | undefined {
  for (let at = error; at instanceof Error; at = at.cause) {
    if (at instanceof RetryableConnectError) return at.runId
    if (at instanceof CallFailed && at.reason === "timed_out") return at.runId
    if (at instanceof Refusal || at instanceof NessaRpcError) {
      const { code, runId } = at
      return outageEndings.some((ending) => code.endsWith(ending)) ? runId : undefined
    }
  }
  return undefined
}
