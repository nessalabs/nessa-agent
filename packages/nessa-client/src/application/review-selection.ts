import type { ConversationPermissionSelectionState } from "../generated/product.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { Refusal } from "./call-errors.js"

export function reviewSelection(
  error: unknown,
): ConversationPermissionSelectionState | undefined {
  if (!(error instanceof Refusal || error instanceof NessaRpcError)) return undefined
  const { details } = error
  if (
    !details ||
    typeof details !== "object" ||
    Array.isArray(details) ||
    Object.keys(details).length !== 1 ||
    !Object.hasOwn(details, "selectionState")
  )
    return undefined
  const { selectionState } = details as { selectionState: unknown }
  return selectionState === "pending" ||
    selectionState === "consumed" ||
    selectionState === "unknown"
    ? selectionState
    : undefined
}
