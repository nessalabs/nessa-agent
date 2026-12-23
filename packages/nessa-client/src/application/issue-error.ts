import { NessaRpcError } from "../ports/rpc-error.js"
import { IssueErrorCode } from "../generated/product.js"

const issueCodes = new Set<string>(Object.values(IssueErrorCode))

export function issueRefusal(error: unknown): IssueErrorCode | undefined {
  const code = error instanceof NessaRpcError ? error.code : undefined
  return typeof code === "string" && issueCodes.has(code)
    ? (code as IssueErrorCode)
    : undefined
}
