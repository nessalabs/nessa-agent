import {
  newCall,
  stepCall,
} from "../../../packages/nessa-client/src/domain/model/call.ts"

const MAX_SENDS = 2

const rulesOf = (kind) => ({
  changes: kind !== "read",
  repeat: kind === "read" ? "safe" : kind,
  maxSends: MAX_SENDS,
})

const OUTCOMES = new Map([
  ["not_connected", "notConnected"],
  ["timed_out", "stopped"],
  ["lost", "lost"],
  ["cancelled", "stopped"],
])

const newsOf = (news, send) => {
  switch (news) {
    case "answer":
      return { type: "answered", send }
    case "lost":
      return { type: "lost", send }
    case "notSent":
      return { type: "not_sent", send, reason: "not_connected" }
    default:
      return { type: "refused", send, applied: news }
  }
}

function eventBetween(prev, next) {
  if (prev.phase === next.phase) return undefined
  if (next.outcome === "stopped")
    return { type: prev.sends % 2 === 0 ? "cancelled" : "timed_out" }
  if (prev.phase === "sent") return newsOf(prev.news[prev.sends - 1], prev.sends)
  return prev.link === "up"
    ? { type: "connected", peer: prev.gateway }
    : { type: prev.link === "closed" ? "closed" : "not_connected" }
}

const step = (state, event) => stepCall(state, event, Object.is)

const nameOf = (event) =>
  event.type === "connected" && event.peer !== "first"
    ? "connected elsewhere"
    : event.type

function stepWith(clientStep) {
  return (prev, next, impl) => {
    const event = eventBetween(prev, next)
    return event === undefined
      ? { action: "elsewhere", state: impl }
      : {
          action: `${impl.phase} ${impl.sends ?? 0}: ${nameOf(event)}`,
          state: clientStep(impl, event),
        }
  }
}

function observe(call) {
  const ending = call.phase === "ended" ? call.ending : undefined
  return {
    phase: call.phase,
    sends: call.phase === "new" ? 0 : call.sends,
    outcome:
      ending === undefined
        ? "none"
        : ending.kind === "failed"
          ? OUTCOMES.get(ending.reason)
          : ending.kind,
    applied: ending?.applied ?? "none",
  }
}

export const clientCallReplay = {
  id: "client-call",
  name: "Call",
  spec: "docs/state/tla/services/client/Call.tla",
  config: "docs/state/tla/services/client/CallReplay.cfg",
  sources: ["packages/nessa-client/src/domain/model/call.ts"],
  defaultSeed: 263401,
  defaultTraces: 500,
  mustReplay: [
    "new 0: connected",
    "new 0: not_connected",
    "new 0: closed",
    "new 0: cancelled",
    "sent 1: answered",
    "sent 1: refused",
    "sent 1: lost",
    "sent 1: not_sent",
    "sent 1: timed_out",
    "waiting 1: connected",
    "waiting 1: connected elsewhere",
    "waiting 1: closed",
    "waiting 1: timed_out",
    "sent 2: answered",
    "sent 2: refused",
    "sent 2: lost",
    "sent 2: not_sent",
    "sent 2: cancelled",
  ],
  init: (tla) => newCall(rulesOf(tla.kind)),
  step: stepWith(step),
  observe,
  expect: (tla) => ({
    phase: tla.phase,
    sends: tla.sends,
    outcome: tla.outcome,
    applied: tla.applied,
  }),
  negativeControls: [
    {
      name: "repeats-anywhere",
      description: "Sends again on whichever gateway the new connection reached.",
      step: stepWith((state, event) => stepCall(state, event, () => true)),
    },
    {
      name: "waits-to-repeat-a-once",
      description: "Waits to send again a call the contract says to send once.",
      step: stepWith((state, event) =>
        step(
          state.phase === "ended"
            ? state
            : { ...state, rules: { ...state.rules, repeat: "safe" } },
          event,
        ),
      ),
    },
    {
      name: "says-no-after-sending",
      description: "Promises that nothing was done after the request was sent.",
      step: stepWith((state, event) => {
        const next = step(state, event)
        return next.phase === "ended" && next.ending.kind === "failed"
          ? { ...next, ending: { ...next.ending, applied: "no" } }
          : next
      }),
    },
  ],
}
