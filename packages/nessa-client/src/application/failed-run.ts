import { RetryableConnectError } from "./connect-retry.js"
import { NessaRpcError } from "./rpc-error.js"

/** The run a request failed in, or undefined when it never reached the gateway. */
export function failedRun(cause: unknown): string | undefined {
  return cause instanceof NessaRpcError || cause instanceof RetryableConnectError
    ? cause.runId
    : undefined
}
