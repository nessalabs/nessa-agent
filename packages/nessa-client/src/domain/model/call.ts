import type { Applied as AppliedWords } from "../../generated/protocol.js"

export type Repeat = "safe" | "remembered" | "once"
export type Applied = (typeof AppliedWords)[keyof typeof AppliedWords]

export const appliedOf = (said: unknown): Applied => (said === "no" ? "no" : "unknown")

export type CallFailure =
  "not_connected" | "too_large" | "lost" | "unreadable" | "cancelled" | "timed_out"

export type CallRules = {
  readonly changes: boolean
  readonly repeat: Repeat
  readonly maxSends: number
}

export type CallEnding =
  | { readonly kind: "answered" }
  | { readonly kind: "refused"; readonly applied: Applied; readonly repeated: boolean }
  | {
      readonly kind: "failed"
      readonly reason: CallFailure
      readonly applied: Applied
    }

export type CallState<Peer> =
  | { readonly phase: "new"; readonly rules: CallRules }
  | {
      readonly phase: "sent" | "waiting"
      readonly rules: CallRules
      readonly sends: number
      readonly peer: Peer
    }
  | { readonly phase: "ended"; readonly sends: number; readonly ending: CallEnding }

export type CallEvent<Peer> =
  | { readonly type: "connected"; readonly peer: Peer }
  | { readonly type: "not_connected" }
  | { readonly type: "closed" }
  | {
      readonly type: "not_sent"
      readonly send: number
      readonly reason: "not_connected" | "too_large"
    }
  | { readonly type: "lost"; readonly send: number }
  | { readonly type: "answered"; readonly send: number }
  | { readonly type: "unreadable"; readonly send: number }
  | { readonly type: "refused"; readonly send: number; readonly applied: Applied }
  | { readonly type: "cancelled" }
  | { readonly type: "timed_out" }

export const MAX_SENDS = 3

export function newCall<Peer>(rules: CallRules): CallState<Peer> {
  if (!Number.isSafeInteger(rules.maxSends) || rules.maxSends < 1)
    throw new RangeError("A call is sent at least once")
  return { phase: "new", rules }
}

export function stepCall<Peer>(
  state: CallState<Peer>,
  event: CallEvent<Peer>,
  samePeer: (first: Peer, now: Peer) => boolean,
): CallState<Peer> {
  if (state.phase === "ended") return state
  const { rules } = state
  const sends = state.phase === "new" ? 0 : state.sends
  const end = (ending: CallEnding): CallState<Peer> => ({ phase: "ended", sends, ending })
  const fail = (reason: CallFailure, mayHaveHappened: boolean) =>
    end({
      kind: "failed",
      reason,
      applied: rules.changes && mayHaveHappened ? "unknown" : "no",
    })

  if (event.type === "cancelled" || event.type === "timed_out")
    return fail(event.type, sends > 0)

  if (event.type === "not_connected" || event.type === "closed") {
    if (state.phase === "new") return fail("not_connected", false)
    return state.phase === "waiting" && event.type === "closed"
      ? fail("lost", true)
      : state
  }

  if (event.type === "connected") {
    if (state.phase === "sent") return state
    if (state.phase === "new") return { phase: "sent", rules, sends: 1, peer: event.peer }
    return samePeer(state.peer, event.peer)
      ? { ...state, phase: "sent", sends: sends + 1 }
      : fail("lost", true)
  }

  if (state.phase !== "sent" || event.send !== sends) return state
  const repeated = sends > 1
  const loseSend = () =>
    rules.repeat !== "once" && sends < rules.maxSends
      ? { ...state, phase: "waiting" as const }
      : fail("lost", true)

  switch (event.type) {
    case "not_sent":
      return event.reason === "not_connected" && repeated
        ? loseSend()
        : fail(event.reason, repeated)
    case "lost":
      return loseSend()
    case "answered":
      return end({ kind: "answered" })
    case "unreadable":
      return fail("unreadable", true)
    case "refused":
      return end({
        kind: "refused",
        applied: !rules.changes ? "no" : repeated ? "unknown" : event.applied,
        repeated,
      })
  }
}
