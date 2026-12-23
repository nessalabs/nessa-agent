export type Repeat = "safe" | "remembered" | "once"
export type Applied = "no" | "unknown"

export type CallFailure = "not_connected" | "lost" | "cancelled" | "timed_out"

export type CallRules = {
  readonly changes: boolean
  readonly repeat: Repeat
  readonly maxSends: number
}

export type CallEnding =
  | { readonly kind: "answered" }
  | { readonly kind: "refused"; readonly applied: Applied }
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
  | { readonly type: "disconnected" }
  | { readonly type: "closed" }
  | { readonly type: "answered"; readonly send: number }
  | { readonly type: "refused"; readonly send: number; readonly applied: Applied }
  | { readonly type: "cancelled" }
  | { readonly type: "timed_out" }

export function newCall<Peer>(rules: CallRules): CallState<Peer> {
  return { phase: "new", rules }
}

export function stepCall<Peer>(
  state: CallState<Peer>,
  event: CallEvent<Peer>,
  samePeer: (first: Peer, now: Peer) => boolean = Object.is,
): CallState<Peer> {
  if (state.phase === "ended") return state
  const sends = state.phase === "new" ? 0 : state.sends
  const end = (ending: CallEnding): CallState<Peer> => ({ phase: "ended", sends, ending })
  const doubt: Applied = state.rules.changes && sends > 0 ? "unknown" : "no"
  const fail = (reason: CallFailure) => end({ kind: "failed", reason, applied: doubt })

  switch (event.type) {
    case "cancelled":
    case "timed_out":
      return fail(event.type)
    case "connected":
      if (state.phase === "sent") return state
      if (state.phase === "new")
        return { phase: "sent", rules: state.rules, sends: 1, peer: event.peer }
      return samePeer(state.peer, event.peer)
        ? { ...state, phase: "sent", sends: sends + 1 }
        : fail("lost")
    case "disconnected":
      if (state.phase === "new") return fail("not_connected")
      if (state.phase === "waiting") return state
      return state.rules.repeat !== "once" && sends < state.rules.maxSends
        ? { ...state, phase: "waiting" }
        : fail("lost")
    case "closed":
      return fail(state.phase === "new" ? "not_connected" : "lost")
    case "answered":
      return state.phase === "sent" && event.send === sends
        ? end({ kind: "answered" })
        : state
    case "refused":
      if (state.phase !== "sent" || event.send !== sends) return state
      return end({
        kind: "refused",
        applied: !state.rules.changes ? "no" : sends > 1 ? "unknown" : event.applied,
      })
  }
}
