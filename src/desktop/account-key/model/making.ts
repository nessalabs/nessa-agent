import type { AccountKeyChange, CloudRefusal, HeldChange } from "../../cloud"
import { outcomeOf, refusalText } from "./refusals"
import type { HeardStanding } from "./who-can-unlock"

export type AccountKeyStepEnd =
  | { readonly kind: "ready" }
  | { readonly kind: "cancelled" }
  | { readonly kind: "failed"; readonly refusal: CloudRefusal }

export interface MakingSession {
  readonly nessaHelps: boolean
  readonly told: boolean
  readonly sent: boolean
  readonly code: "unasked" | "asked" | "made"
}

export const newMaking: MakingSession = {
  nessaHelps: false,
  told: false,
  sent: false,
  code: "unasked",
}

export interface MakingWhere {
  readonly opening: boolean
  readonly vaultHere: boolean
}

export type MakingAgain = "read" | "retry" | "send"

export type MakingView =
  | { readonly kind: "working" }
  | { readonly kind: "ready" }
  | { readonly kind: "tell"; readonly offersHelp: boolean }
  | { readonly kind: "send" }
  | { readonly kind: "make_code" }
  | { readonly kind: "open_here" }
  | { readonly kind: "check_replaced" }
  | {
      readonly kind: "problem"
      readonly refusal: CloudRefusal
      readonly again: MakingAgain | undefined
    }

export function makingView(
  { value: standing, refusal }: HeardStanding,
  change: HeldChange<AccountKeyChange>,
  { nessaHelps, told, sent, code }: MakingSession,
  { opening, vaultHere }: MakingWhere,
): MakingView {
  if (code === "asked") return { kind: "make_code" }
  if (standing?.kind === "open") return { kind: "ready" }
  const outcome = outcomeOf(change, refusal)
  const making = change.kind !== "none" && change.change.kind === "create"
  const busy = outcome.kind === "busy"
  if (standing && standing.kind !== "none" && !(making && busy))
    return { kind: standing.kind === "replaced" ? "check_replaced" : "open_here" }
  if (busy || opening) return { kind: "working" }
  if (outcome.kind === "unsure") return problem(outcome.refusal, "retry")
  if (refusal) return problem(refusal, "read")
  if (standing === undefined) return { kind: "working" }
  const offersHelp = standing.kind === "none" && standing.nessaHelps !== undefined
  if (nessaHelps && !offersHelp) return { kind: "tell", offersHelp }
  if (outcome.kind === "refused")
    return outcome.refusal.kind === "recovery_code_missing" && vaultHere
      ? code === "unasked"
        ? { kind: "make_code" }
        : problem(notMadeYet, "send")
      : problem(outcome.refusal, "send")
  if (!told) return { kind: "tell", offersHelp }
  return sent ? problem(notMadeYet, "send") : { kind: "send" }
}

const notMadeYet: CloudRefusal = { kind: "unavailable" }

function problem(refusal: CloudRefusal, again: MakingAgain): MakingView {
  return { kind: "problem", refusal, again: settles(refusal) ? undefined : again }
}

function settles({ kind }: CloudRefusal): boolean {
  return ["signed_out", "paused", "not_available", "recovery_code_missing"].includes(kind)
}

export function makingText(refusal: CloudRefusal): string {
  if (refusal === notMadeYet) return "Nessa Cloud doesn’t have it yet."
  return refusal.kind === "recovery_code_missing"
    ? "First make a recovery code on the computer this account is on, in Settings › Security."
    : refusalText(refusal)
}
