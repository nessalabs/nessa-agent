import type { AccountKeyChange, CloudRefusal, HeldChange } from "../../cloud"
import { outcomeOf } from "./refusals"
import type { HeardStanding } from "./who-can-unlock"

export type AccountKeyStepEnd =
  | { readonly kind: "ready" }
  | { readonly kind: "cancelled" }
  | { readonly kind: "failed"; readonly refusal: CloudRefusal }

export interface MakingSession {
  readonly sent: boolean
  readonly codeMade: boolean
}

export const newMaking: MakingSession = { sent: false, codeMade: false }

export type MakingAgain = "read" | "retry" | "send"

export type MakingView =
  | { readonly kind: "working" }
  | { readonly kind: "ready" }
  | { readonly kind: "send" }
  | { readonly kind: "make_code" }
  | { readonly kind: "open_here" }
  | {
      readonly kind: "problem"
      readonly refusal: CloudRefusal
      readonly again: MakingAgain | undefined
    }

export function makingView(
  { value: standing, refusal }: HeardStanding,
  change: HeldChange<AccountKeyChange>,
  { sent, codeMade }: MakingSession,
): MakingView {
  if (standing?.kind === "open") return { kind: "ready" }
  const outcome = outcomeOf(change, refusal)
  const making = change.kind !== "none" && change.change.kind === "create"
  const busy = outcome.kind === "busy"
  if (standing && standing.kind !== "none" && !(making && busy))
    return { kind: "open_here" }
  if (busy) return { kind: "working" }
  if (outcome.kind === "unsure") return problem(outcome.refusal, "retry")
  if (refusal) return problem(refusal, "read")
  if (standing === undefined) return { kind: "working" }
  if (outcome.kind === "refused")
    return outcome.refusal.kind === "recovery_code_missing" && !codeMade
      ? { kind: "make_code" }
      : problem(outcome.refusal, "send")
  return sent ? problem({ kind: "unavailable" }, "send") : { kind: "send" }
}

function problem(refusal: CloudRefusal, again: MakingAgain): MakingView {
  return { kind: "problem", refusal, again: settles(refusal) ? undefined : again }
}

function settles({ kind }: CloudRefusal): boolean {
  return ["signed_out", "paused", "not_available", "recovery_code_missing"].includes(kind)
}
