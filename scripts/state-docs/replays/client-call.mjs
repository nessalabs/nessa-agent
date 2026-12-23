import { isDeepStrictEqual } from "node:util"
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
  ["timed_out", "timedOut"],
  ["lost", "lost"],
  ["cancelled", "cancelled"],
])

function eventBetween(prev, next) {
  if (prev.phase === "new" && next.phase !== "new")
    return prev.link === "up"
      ? { type: "connected", peer: prev.gateway }
      : { type: "disconnected" }
  if (prev.link === "up" && next.link === "down") return { type: "disconnected" }
  if (prev.link === "down" && next.link === "up")
    return { type: "connected", peer: next.gateway }
  if (prev.link === "down" && next.link === "closed") return { type: "closed" }
  if (prev.phase !== "ended" && next.phase === "ended") {
    if (next.outcome === "cancelled") return { type: "cancelled" }
    if (next.outcome === "timedOut") return { type: "timed_out" }
    return prev.reply === "answer"
      ? { type: "answered", send: prev.sends }
      : { type: "refused", send: prev.sends, applied: prev.reply }
  }
  return undefined
}

function stepWith(step) {
  return (prev, next, impl) => {
    const event = isDeepStrictEqual(prev, next) ? undefined : eventBetween(prev, next)
    if (event === undefined || (impl.phase === "new" && next.phase === "new"))
      return { action: "elsewhere", state: impl }
    return { action: event.type, state: step(impl, event) }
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
  config: "docs/state/tla/services/client/Call.cfg",
  sources: ["packages/nessa-client/src/domain/model/call.ts"],
  defaultSeed: 263401,
  init: (tla) => newCall(rulesOf(tla.kind)),
  step: stepWith(stepCall),
  observe,
  expect: (tla) => ({
    phase: tla.phase,
    sends: tla.sends,
    outcome: tla.outcome,
    applied: tla.applied,
  }),
  negativeControls: [
    {
      name: "waits-to-repeat-a-once",
      description: "Waits to send again a call the contract says to send once.",
      step: stepWith((state, event) =>
        stepCall(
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
        const next = stepCall(state, event)
        return next.phase === "ended" && next.ending.kind === "failed"
          ? { ...next, ending: { ...next.ending, applied: "no" } }
          : next
      }),
    },
  ],
}
