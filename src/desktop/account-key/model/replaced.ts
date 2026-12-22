import type { AccountKeyChange, HeldChange } from "../../cloud"
import { outcomeOf, refusalText, type Outcome } from "./refusals"
import type { HeardStanding } from "./who-can-unlock"

export type ReplacedStep = "ask" | "code"

export type ReplacedView =
  | { readonly kind: "reading" }
  | { readonly kind: "unread"; readonly text: string }
  | { readonly kind: "done" }
  | { readonly kind: "open_here" }
  | {
      readonly kind: ReplacedStep
      readonly version: number
      readonly busy: boolean
      readonly doing: "accept" | "take_back" | undefined
      readonly alert: string | undefined
      readonly again: "change" | "read" | undefined
    }

export function replacedView(
  { value: standing, refusal }: HeardStanding,
  change: HeldChange<AccountKeyChange>,
  step: ReplacedStep,
): ReplacedView {
  if (standing === undefined)
    return refusal ? { kind: "unread", text: refusalText(refusal) } : { kind: "reading" }
  if (standing.kind === "locked" || standing.kind === "waiting")
    return { kind: "open_here" }
  if (standing.kind !== "replaced") return { kind: "done" }
  const { version } = standing
  const outcome = outcomeOf(change, refusal)
  const asked = change.kind === "none" ? undefined : change.change
  const older = asked?.kind === "accept_replaced" && asked.version !== version
  const busy = outcome.kind === "busy"
  const view = { kind: older ? "ask" : step, version, busy, again: undefined } as const
  if (older && !busy && outcome.kind !== "unread")
    return {
      ...view,
      doing: undefined,
      alert: "Your key was replaced once more. Check again.",
    }
  return {
    ...view,
    doing: busy ? doingOf(asked) : undefined,
    alert: alertFor(outcome),
    again:
      outcome.kind === "unsure"
        ? "change"
        : outcome.kind === "unread"
          ? "read"
          : undefined,
  }
}

function doingOf(asked: AccountKeyChange | undefined) {
  if (asked?.kind === "accept_replaced") return "accept"
  return asked?.kind === "use_recovery_code" ? "take_back" : undefined
}

function alertFor(outcome: Outcome): string | undefined {
  switch (outcome.kind) {
    case "none":
    case "busy":
      return undefined
    case "unread":
      return refusalText(outcome.refusal)
    case "unsure":
      return `${refusalText(outcome.refusal)} Try again.`
    case "refused":
      return outcome.refusal.kind === "wrong_code"
        ? "That code doesn’t fit. If you just made a new one, use the one you had before."
        : refusalText(outcome.refusal)
  }
}

export type NewCodeStep = "old_code" | "lost"

export type NewCodeView =
  | { readonly kind: "reading" }
  | { readonly kind: "unread"; readonly text: string }
  | { readonly kind: "done" }
  | {
      readonly kind: NewCodeStep
      readonly busy: boolean
      readonly alert: string | undefined
      readonly again: "change" | "read" | undefined
    }

export function newCodeView(
  { value: standing, refusal }: HeardStanding,
  change: HeldChange<AccountKeyChange>,
  step: NewCodeStep,
): NewCodeView {
  if (standing === undefined)
    return refusal ? { kind: "unread", text: refusalText(refusal) } : { kind: "reading" }
  if (standing.kind !== "open" || !standing.codeWaits) return { kind: "done" }
  const outcome = outcomeOf(change, refusal)
  const again =
    outcome.kind === "unsure" ? "change" : outcome.kind === "unread" ? "read" : undefined
  return {
    kind: step,
    busy: outcome.kind === "busy",
    alert:
      outcome.kind === "refused" && outcome.refusal.kind === "wrong_code"
        ? "That’s not your old recovery code. Check it and try again."
        : alertFor(outcome),
    again,
  }
}

export interface AskingReplaced {
  readonly elsewhere: number
  readonly showing: boolean
  readonly version: number | undefined
  readonly putOff: number | undefined
}

export const notAsking: AskingReplaced = {
  elsewhere: 0,
  showing: false,
  version: undefined,
  putOff: undefined,
}

export type AskingReplacedEvent =
  | { readonly type: "replaced"; readonly version: number }
  | { readonly type: "not_replaced" }
  | { readonly type: "signed_out" }
  | { readonly type: "opened_elsewhere" }
  | { readonly type: "closed_elsewhere"; readonly version: number | undefined }
  | { readonly type: "close" }

export function askingReplacedReducer(
  state: AskingReplaced,
  event: AskingReplacedEvent,
): AskingReplaced {
  const { elsewhere, showing, version, putOff } = state
  switch (event.type) {
    case "replaced":
      return event.version === version
        ? state
        : asked({ ...state, version: event.version })
    case "not_replaced":
      return version === undefined && putOff === undefined
        ? state
        : { ...notAsking, elsewhere, showing }
    case "signed_out":
      return { ...notAsking, elsewhere }
    case "opened_elsewhere":
      return { ...state, elsewhere: elsewhere + 1, showing: false }
    case "closed_elsewhere":
      return asked({
        ...state,
        elsewhere: elsewhere - 1,
        putOff: newest(putOff, event.version),
      })
    case "close":
      return { ...state, showing: false, putOff: newest(putOff, version) }
  }
}

function asked(state: AskingReplaced): AskingReplaced {
  const { elsewhere, showing, version, putOff } = state
  return elsewhere === 0 && version !== undefined && version > (putOff ?? 0)
    ? { ...state, showing: true }
    : { ...state, showing: showing && elsewhere === 0 }
}

function newest(one: number | undefined, other: number | undefined) {
  return one === undefined || (other !== undefined && other > one) ? other : one
}
