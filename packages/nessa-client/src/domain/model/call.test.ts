import { describe, expect, it } from "vitest"
import {
  checkReachable,
  reachableStates,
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
type SendEvent = Extract<CallEvent<Peer>, { send: number }>

type World = {
  readonly call: CallState<Peer>
  readonly rules: CallRules
  readonly link: "up" | "down" | "closed"
  readonly peer: Peer
  readonly working: readonly number[]
  readonly effects: number
  readonly news: readonly SendEvent[]
  readonly strayed: boolean
  readonly endings: number
  readonly endedBy: number
}

type Action =
  | { do: "look" }
  | { do: "stop"; as: "cancelled" | "timed_out" }
  | { do: "drop"; to: "down" | "closed" }
  | { do: "reconnect"; peer: Peer }
  | { do: "work"; send: number; says: "answered" | "unknown" | "unreadable" }
  | { do: "refuse"; send: number }
  | { do: "not-sent"; reason: "not_connected" | "too_large" }
  | { do: "read"; news: SendEvent }

type Step = (state: CallState<Peer>, event: CallEvent<Peer>) => CallState<Peer>

const SENDS = 3
const step: Step = (state, event) => stepCall(state, event, Object.is)
const kinds: readonly CallRules[] = [
  { changes: false, repeat: "safe", maxSends: SENDS },
  { changes: true, repeat: "safe", maxSends: SENDS },
  { changes: true, repeat: "remembered", maxSends: SENDS },
  { changes: true, repeat: "once", maxSends: SENDS },
]

const sendsOf = (call: CallState<Peer>) => (call.phase === "new" ? 0 : call.sends)
const heard = (world: World, send: number) =>
  world.news.some((news) => news.send === send)

function actionsOf(world: World): readonly Action[] {
  const { call, link, working, news } = world
  const newest = sendsOf(call)
  return [
    { do: "stop", as: "cancelled" },
    { do: "stop", as: "timed_out" },
    ...(call.phase === "new" || (call.phase === "waiting" && link !== "down")
      ? [{ do: "look" as const }]
      : []),
    ...(link === "up" ? [{ do: "drop" as const, to: "down" as const }] : []),
    ...(link === "closed" ? [] : [{ do: "drop" as const, to: "closed" as const }]),
    ...(link === "down"
      ? [
          { do: "reconnect" as const, peer: "home" as const },
          ...(call.phase === "new"
            ? []
            : [{ do: "reconnect" as const, peer: "elsewhere" as const }]),
        ]
      : []),
    ...working.flatMap((send) => [
      { do: "work" as const, send, says: "answered" as const },
      { do: "work" as const, send, says: "unknown" as const },
      { do: "work" as const, send, says: "unreadable" as const },
      { do: "refuse" as const, send },
    ]),
    ...(call.phase === "sent" && working.includes(newest) && !heard(world, newest)
      ? [
          { do: "not-sent" as const, reason: "not_connected" as const },
          { do: "not-sent" as const, reason: "too_large" as const },
        ]
      : []),
    ...news.map((item) => ({ do: "read" as const, news: item })),
  ]
}

const worldStep =
  (clientStep: Step) =>
  (world: World, action: Action): World => {
    const tell = (event: CallEvent<Peer>): World => {
      const call = clientStep(world.call, event)
      const sent = sendsOf(call) > sendsOf(world.call)
      const ended = call.phase === "ended" && call !== world.call
      return {
        ...world,
        call,
        working: sent ? [...world.working, sendsOf(call)] : world.working,
        strayed: world.strayed || (sent && world.peer !== "home"),
        endings: world.endings + (ended ? 1 : 0),
        endedBy: ended && "send" in event ? event.send : world.endedBy,
      }
    }
    const say = (news: SendEvent) =>
      heard(world, news.send) ? world.news : [...world.news, news]
    switch (action.do) {
      case "look":
        return tell(
          world.link === "up"
            ? { type: "connected", peer: world.peer }
            : { type: "unavailable" },
        )
      case "stop":
        return tell({ type: action.as })
      case "read":
        return tell(action.news)
      case "reconnect":
        return { ...world, link: "up", peer: action.peer }
      case "drop": {
        const newest = sendsOf(world.call)
        return {
          ...world,
          link: action.to,
          news:
            world.link === "up" && newest > 0
              ? say({ type: "lost", send: newest })
              : world.news,
        }
      }
      case "not-sent": {
        const newest = sendsOf(world.call)
        return {
          ...world,
          working: world.working.filter((send) => send !== newest),
          news: say({ type: "not_sent", send: newest, reason: action.reason }),
        }
      }
      case "refuse":
        return {
          ...world,
          working: world.working.filter((send) => send !== action.send),
          news: say({ type: "refused", send: action.send, applied: "no" }),
        }
      case "work": {
        const { changes, repeat } = world.rules
        const already = repeat !== "once" && world.effects > 0
        return {
          ...world,
          working: world.working.filter((send) => send !== action.send),
          effects: changes && !already ? world.effects + 1 : world.effects,
          news: say(
            action.says === "unknown"
              ? { type: "refused", send: action.send, applied: "unknown" }
              : { type: action.says, send: action.send },
          ),
        }
      }
    }
  }

const ending = (world: World) =>
  world.call.phase === "ended" ? world.call.ending : undefined
const doubt = (world: World) => {
  const end = ending(world)
  return end === undefined || end.kind === "answered" ? undefined : end.applied
}

const invariants: readonly Invariant<World, Action>[] = [
  { name: "told once", check: (world) => world.endings <= 1 },
  { name: "sends are bounded", check: (world) => sendsOf(world.call) <= SENDS },
  {
    name: "once is sent once",
    check: (world) => world.rules.repeat !== "once" || sendsOf(world.call) <= 1,
  },
  { name: "done at most once", check: (world) => world.effects <= 1 },
  { name: "one gateway", check: (world) => !world.strayed },
  {
    name: "ended by the newest send",
    check: (world) => world.endedBy === 0 || world.endedBy === sendsOf(world.call),
  },
  {
    name: "no means not done",
    check: (world) => doubt(world) !== "no" || world.effects === 0,
  },
  {
    name: "unknown needs a send that could change something",
    check: (world) =>
      doubt(world) !== "unknown" || (world.rules.changes && sendsOf(world.call) > 0),
  },
  {
    name: "answered means done",
    check: (world) =>
      ending(world)?.kind !== "answered" || !world.rules.changes || world.effects > 0,
  },
  {
    name: "a time limit ends it from anywhere",
    check: (world) => step(world.call, { type: "timed_out" }).phase === "ended",
  },
  {
    name: "a waiting call ends when the connection is closed for good",
    check: (world) =>
      world.call.phase !== "waiting" ||
      step(world.call, { type: "unavailable" }).phase === "ended",
  },
]

const specOf = (rules: CallRules, clientStep: Step) => ({
  initial: {
    call: newCall<Peer>(rules),
    rules,
    link: "up" as const,
    peer: "home" as const,
    working: [],
    effects: 0,
    news: [],
    strayed: false,
    endings: 0,
    endedBy: 0,
  } satisfies World as World,
  actions: actionsOf,
  step: worldStep(clientStep),
  key: (world: World) =>
    JSON.stringify({
      ...world,
      working: [...world.working].sort(),
      news: [...world.news].sort((a, b) => a.send - b.send),
    }),
  maxStates: 100_000,
})

const explore = (rules: CallRules, clientStep: Step) =>
  checkReachable<World, Action>({ ...specOf(rules, clientStep), invariants })

const always =
  (rules: Partial<CallRules>): Step =>
  (state, event) =>
    step(
      state.phase === "ended" ? state : { ...state, rules: { ...state.rules, ...rules } },
      event,
    )
const endAs =
  (applied: (event: CallEvent<Peer>, was: Applied) => Applied): Step =>
  (state, event) => {
    const next = step(state, event)
    return next === state || next.phase !== "ended" || next.ending.kind === "answered"
      ? next
      : {
          ...next,
          ending: { ...next.ending, applied: applied(event, next.ending.applied) },
        }
  }

const broken: readonly (readonly [string, string, Step])[] = [
  ["repeats a call marked once", "once is sent once", always({ repeat: "safe" })],
  ["repeats without a bound", "sends are bounded", always({ maxSends: SENDS + 1 })],
  [
    "repeats on any gateway",
    "one gateway",
    (state, event) => stepCall(state, event, () => true),
  ],
  [
    "believes a repeat's refusal",
    "no means not done",
    endAs((event, was) => (event.type === "refused" ? event.applied : was)),
  ],
  [
    "doubts everything",
    "unknown needs a send that could change something",
    endAs(() => "unknown"),
  ],
  [
    "passes on a doubt about a read",
    "unknown needs a send that could change something",
    endAs((event, was) => (event.type === "refused" ? event.applied : was)),
  ],
  [
    "takes news of an earlier send for the newest",
    "ended by the newest send",
    (state, event) =>
      step(state, "send" in event ? { ...event, send: sendsOf(state) } : event),
  ],
  [
    "answers after the call ended",
    "told once",
    (state, event) =>
      state.phase === "ended" && event.type === "answered"
        ? { ...state, ending: { kind: "answered" } }
        : step(state, event),
  ],
]

describe("one call", () => {
  it.each(kinds)(
    "[CALL-004|property|every-reachable-state] holds its rules when $repeat, changes $changes",
    (rules) => {
      const result = explore(rules, step)
      expect(result.violation).toBeUndefined()
      expect(result.truncated).toBe(false)
    },
  )

  it("[CALL-004|property|repeats-can-succeed] can be answered on its last send, unless marked once", () => {
    for (const rules of kinds) {
      const answeredOn = reachableStates(specOf(rules, step))
        .states.filter(({ state }) => ending(state)?.kind === "answered")
        .map(({ state }) => sendsOf(state.call))
      expect(Math.max(...answeredOn)).toBe(rules.repeat === "once" ? 1 : SENDS)
    }
  })

  it.each(broken)(
    "[CALL-004|property|broken-steps-are-caught] catches a step that %s",
    (_name, invariant, brokenStep) => {
      const only = invariants.filter(({ name }) => name === invariant)
      const found = kinds.map(
        (rules) =>
          checkReachable<World, Action>({
            ...specOf(rules, brokenStep),
            invariants: only,
          }).violation?.invariant,
      )
      expect(found).toContain(invariant)
    },
  )

  it("[CALL-004|property|at-least-one-send] refuses a bound that allows no send", () => {
    for (const maxSends of [0, -1, 1.5, Number.NaN])
      expect(() => newCall({ changes: true, repeat: "safe", maxSends })).toThrow(
        RangeError,
      )
  })
})
