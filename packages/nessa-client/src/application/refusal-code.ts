import { NessaRpcError } from "../ports/rpc-error.js"
import { Refusal } from "./call-errors.js"

export function refusalCode(error: unknown): string | undefined {
  for (let at = error; at instanceof Error; at = at.cause)
    if (at instanceof Refusal || at instanceof NessaRpcError) return at.code || undefined
  return undefined
}
