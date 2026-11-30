import { NessaRpcError } from "./rpc-error.js"
import { IssueErrorCode } from "../generated/product.js"

const issueCodes = new Set<string>(Object.values(IssueErrorCode))

/**
 * The code an `issue.*` method was refused with, when it is one this build
 * knows. `undefined` means there was no answer (the connection went, the
 * deadline passed) or the code is not an issue code: the write may or may not
 * have landed, and nothing is retried for you. The issue feed says which.
 */
export function issueRefusal(error: unknown): IssueErrorCode | undefined {
  const code = error instanceof NessaRpcError ? error.code : undefined
  return typeof code === "string" && issueCodes.has(code)
    ? (code as IssueErrorCode)
    : undefined
}
