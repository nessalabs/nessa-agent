import { NessaRpcError, type BudgetErrorCode } from "@nessa/client/internal"
import type { LimitRefusal } from "../model/limit-editor"

const retry = "That didn’t go through. Try again."

const texts: Readonly<Record<BudgetErrorCode, string>> = {
  invalid_request: "That amount can’t be used.",
  revision_conflict: "Limits changed just now. Try again.",
  budget_subject_not_found: "That team or person isn’t there any more.",
  budget_capacity: "This organization has as many limits as it can hold.",
  budget_store_unavailable: retry,
  usage_window_too_long: retry,
}

export function limitRefusalText({ code }: LimitRefusal): string {
  return code !== undefined && Object.hasOwn(texts, code)
    ? texts[code as BudgetErrorCode]
    : retry
}

export function forbidden(error: unknown): boolean {
  return error instanceof NessaRpcError && error.code === "forbidden"
}

export function usageRefusalText(error: unknown): string {
  return forbidden(error)
    ? "Only an admin of this organization sees usage."
    : "Usage couldn’t be read."
}

export function unreadText({
  what,
  error,
}: {
  readonly what: "usage" | "limits"
  readonly error: unknown
}): string {
  return what === "limits" && !forbidden(error)
    ? "Limits couldn’t be read."
    : usageRefusalText(error)
}
