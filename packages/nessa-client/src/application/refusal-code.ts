import { NessaRpcError } from "../ports/rpc-error.js"

export function refusalCode(error: unknown): string | undefined {
  for (let at = error; at instanceof Error; at = at.cause)
    if (at instanceof NessaRpcError) return at.code
  return undefined
}
