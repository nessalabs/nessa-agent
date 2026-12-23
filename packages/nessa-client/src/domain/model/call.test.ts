import { describe, expect, it } from "vitest"
import {
  checkReachable,
  type Invariant,
} from "../../../../../src/desktop/model/check-reachable"
import {
  newCall,
  stepCall,
  type Applied,
  type CallEvent,
  type CallRules,
  type CallState,
} from "./call"

type Peer = "home" | "elsewhere"
type Reply = { send: number; kind: "answered" } | { send: number; applied: Applied }

type World = {
  readonly call: CallState<Peer>
  readonly rules: CallRules
  readonly working: readonly number[]
  readonly effects: number
  readonly replies: readonly Reply[]
  readonly strayed: boolean
  readonly endings: number
}

type Action =
  | { do: "client"; event: CallEvent<Peer> }
  | { do: "work"; send: number; says: "answered" | "unknown" }
  | { do: "refuse"; send: number }
  | { do: "deliver"; reply: Reply }

const MAX_SENDS = 3
const kinds: readonly CallRules[] = [
  { changes: false, repeat: "safe", maxSends: MAX_SENDS },
  { changes: true, repeat: "safe", maxSends: MAX_SENDS },
  { changes: true, repeat: "remembered", maxSends: MAX_SENDS },
  { changes: true, repeat: "once", maxSends: MAX_SENDS },
]

type Step = typeof stepCall<Peer>

const clientEvents: readonly CallEvent<Peer>[] = [
  { type: "connected", peer: "home" },
  { type: "connected", peer: "elsewhere" },
  { type: "disconnected" },
  { type: "closed" },
  { type: "cancelled" },
  { type: "timed_out" },
]

const sendsOf = (call: CallState<Peer>) => (call.phase === "new" ? 0 : call.sends)

function actionsOf(world: World): readonly Action[] {
  return [
    ...clientEvents
      .filter(
        (event) =>
          !(
            world.call.phase === "new" &&
            event.type === "connected" &&
            event.peer !== "home"
          ),
      )
      .map((event) => ({ do: "client" as const, event })),
    ...world.working.flatMap((send) => [
      { do: "work" as const, send, says: "answered" as const },
      { do: "work" as const, send, says: "unknown" as const },
      { do: "refuse" as const, send },
    ]),
    ...world.replies.map((reply) => ({ do: "deliver" as const, reply })),
  ]
}

const worldStep =
  (step: Step) =>
  (world: World, action: Action): World => {
    if (action.do === "client" || action.do === "deliver") {
      const event: CallEvent<Peer> =
        action.do === "client"
          ? action.event
          : "kind" in action.reply
            ? { type: "answered", send: action.reply.send }
            : { type: "refused", send: action.reply.send, applied: action.reply.applied }
      const call = step(world.call, event)
      const sent = sendsOf(call) > sendsOf(world.call)
      return {
        ...world,
        call,
        working: sent ? [...world.working, sendsOf(call)] : world.working,
        strayed:
          world.strayed ||
          (sent && event.type === "connected" && event.peer === "elsewhere"),
        endings: world.endings + (call.phase === "ended" && call !== world.call ? 1 : 0),
      }
    }
    const working = world.working.filter((send) => send !== action.send)
    if (action.do === "refuse")
      return {
        ...world,
        working,
        replies: [...world.replies, { send: action.send, applied: "no" }],
      }
    const { changes, repeat } = world.rules
    const doneBefore = repeat === "remembered" && world.effects > 0
    return {
      ...world,
      working,
      effects: changes && !doneBefore ? world.effects + 1 : world.effects,
      replies: [
        ...world.replies,
        action.says === "answered"
          ? { send: action.send, kind: "answered" }
          : { send: action.send, applied: "unknown" },
      ],
    }
  }

const ending = (world: World) =>
  world.call.phase === "ended" ? world.call.ending : undefined

const invariants: readonly Invariant<World, Action>[] = [
  { name: "told once", check: (world) => world.endings <= 1 },
  { name: "sends are bounded", check: (world) => sendsOf(world.call) <= MAX_SENDS },
  {
    name: "once is sent once",
    check: (world) => world.rules.repeat !== "once" || sendsOf(world.call) <= 1,
  },
  {
    name: "done at most once",
    check: (world) => world.rules.repeat === "safe" || world.effects <= 1,
  },
  { name: "one gateway", check: (world) => !world.strayed },
  {
    name: "no means not done",
    check: (world) => {
      const end = ending(world)
      return end === undefined || end.kind === "answered" || end.applied !== "no"
        ? true
        : world.effects === 0
    },
  },
  {
    name: "answered means done",
    check: (world) =>
      ending(world)?.kind !== "answered" || !world.rules.changes || world.effects > 0,
  },
  {
    name: "a call that changes nothing always says no",
    check: (world) => {
      const end = ending(world)
      return world.rules.changes || end?.kind !== "failed" || end.applied === "no"
    },
  },
]

const explore = (rules: CallRules, step: Step) =>
  checkReachable<World, Action>({
    initial: {
      call: newCall(rules),
      rules,
      working: [],
      effects: 0,
      replies: [],
      strayed: false,
      endings: 0,
    },
    actions: actionsOf,
    step: worldStep(step),
    maxStates: 60_000,
    invariants,
  })

const broken: readonly (readonly [string, string, Step])[] = [
  [
    "repeats a call marked once",
    "once is sent once",
    (state, event) =>
      stepCall(
        state.phase === "ended"
          ? state
          : { ...state, rules: { ...state.rules, repeat: "safe" } },
        event,
      ),
  ],
  [
    "repeats on any gateway",
    "one gateway",
    (state, event) => stepCall(state, event, () => true),
  ],
  [
    "believes a repeat's refusal",
    "no means not done",
    (state, event) => {
      const next = stepCall(state, event)
      return next !== state && next.phase === "ended" && event.type === "refused"
        ? { ...next, ending: { kind: "refused", applied: event.applied } }
        : next
    },
  ],
  [
    "answers after the call ended",
    "told once",
    (state, event) =>
      state.phase === "ended" && event.type === "answered"
        ? { ...state, ending: { kind: "answered" } }
        : stepCall(state, event),
  ],
]

describe("one call", () => {
  it.each(kinds)(
    "[CALL-004|property|every-reachable-state] holds its rules when $repeat, changes $changes",
    (rules) => {
      const result = explore(rules, stepCall)
      expect(result.violation).toBeUndefined()
      expect(result.truncated).toBe(false)
      expect(result.visited).toBeGreaterThan(20)
    },
  )

  it.each(broken)(
    "[CALL-004|property|broken-steps-are-caught] catches a step that %s",
    (_name, invariant, step) => {
      const found = kinds.map((rules) => explore(rules, step).violation?.invariant)
      expect(found).toContain(invariant)
    },
  )
})
