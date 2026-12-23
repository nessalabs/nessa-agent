import { RetryableConnectError } from "./connect-retry.js"
import { NessaRpcError } from "./rpc-error.js"

export function failedRun(cause: unknown): string | undefined {
  return cause instanceof NessaRpcError || cause instanceof RetryableConnectError
    ? cause.runId
    : undefined
}
