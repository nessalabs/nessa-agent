import type { AccountKeyChange, CloudRefusal, HeldChange, KeyRequest } from "../../cloud"
import { outcomeOf, refusalText, runAfter, saysNo } from "./refusals"

export interface Approving {
  readonly shown: KeyRequest | undefined
  readonly putOff: readonly string[]
}

export const noneApproving: Approving = { shown: undefined, putOff: [] }

export type ApprovingEvent =
  | {
      readonly type: "requests"
      readonly requests: readonly KeyRequest[]
      readonly answering: boolean
    }
  | { readonly type: "close" }

export function approvingReducer(state: Approving, event: ApprovingEvent): Approving {
  switch (event.type) {
    case "requests": {
      const waiting = (id: string) =>
        event.requests.some(({ requestId }) => requestId === id)
      const { shown } = state
      const putOff = state.putOff.filter(waiting)
      const next = () =>
        event.requests.find(({ requestId }) => !putOff.includes(requestId))
      const kept = event.answering || (shown && waiting(shown.requestId)) ? shown : next()
      return kept === shown && putOff.length === state.putOff.length
        ? state
        : { shown: kept, putOff }
    }
    case "close":
      return state.shown
        ? { shown: undefined, putOff: [...state.putOff, state.shown.requestId] }
        : state
  }
}

export function holdsRequest(
  change: HeldChange<AccountKeyChange>,
  readRefusal: CloudRefusal | undefined,
): boolean {
  if (readRefusal?.kind === "signed_out") return false
  if (change.kind === "none") return false
  return change.kind !== "refused" || saysNo(change.refusal)
}

export interface AnswerView {
  readonly alert: string | undefined
  readonly runId?: string | undefined
  readonly offers: "answers" | "change_again" | "read_again" | "close"
  readonly busy: boolean
  readonly doing: "approve" | "turn_away" | undefined
}

export function answerView(
  { requestId, name }: KeyRequest,
  change: HeldChange<AccountKeyChange>,
  readRefusal: CloudRefusal | undefined,
): AnswerView {
  const outcome = outcomeOf(change, readRefusal)
  const asked = change.kind === "none" ? undefined : change.change
  const answer =
    (asked?.kind === "approve" || asked?.kind === "turn_away") &&
    asked.requestId === requestId
      ? asked.kind
      : undefined
  const idle = {
    alert: undefined,
    offers: "answers",
    busy: false,
    doing: undefined,
  } as const
  if (outcome.kind === "busy") return { ...idle, busy: true, doing: answer }
  if (outcome.kind === "unread")
    return {
      ...idle,
      alert: refusalText(outcome.refusal),
      runId: runAfter(outcome),
      offers: "read_again",
    }
  if (outcome.kind === "none" || answer === undefined) return idle
  const { refusal } = outcome
  if (outcome.kind === "unsure")
    return {
      ...idle,
      alert: `${refusalText(refusal)} Try again.`,
      runId: runAfter(outcome),
      offers: "change_again",
    }
  if (refusal.kind === "gone")
    return { ...idle, alert: `${name} is no longer asking.`, offers: "close" }
  if (refusal.kind === "wrong_code")
    return {
      ...idle,
      alert: "The number changed. Close this and compare again.",
      offers: "close",
    }
  if (refusal.kind === "recovery_code_needed")
    return {
      ...idle,
      alert: `${name} may already be in. If it isn’t yours, remove it under “Devices on your account” in Settings › Accounts.`,
      offers: "close",
    }
  return { ...idle, alert: refusalText(refusal) }
}
