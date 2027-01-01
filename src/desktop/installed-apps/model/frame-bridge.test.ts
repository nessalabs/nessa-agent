import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  bridgeStep,
  openBridge,
  type BridgeContext,
  type BridgeEffect,
  type BridgeEvent,
  type BridgeLimits,
  type BridgeShown,
  type BridgeState,
} from "./frame-bridge"

interface World {
  readonly bridge: BridgeState
  readonly endedSeen: boolean
  readonly staleSent: boolean
  readonly strayPost: boolean
  readonly sentAfterEnd: boolean
  readonly doubleAnswer: boolean
  readonly listened: boolean
  readonly told: BridgeContext | undefined
  readonly contextStray: boolean
  readonly commandStray: boolean
  readonly commandMissed: boolean
  readonly appliedWrong: boolean
  readonly givenUp: readonly string[]
  readonly givenUpSent: boolean
  readonly lost: boolean
}

const limits: BridgeLimits = { calls: 2, bytes: 48, follows: 2 }
const shown: BridgeShown = { view: "main", place: "pane" }
const large = { note: "01234567" }

type Step = typeof bridgeStep

const start: World = {
  bridge: openBridge("student-workspace", shown, limits),
  endedSeen: false,
  staleSent: false,
  strayPost: false,
  sentAfterEnd: false,
  doubleAnswer: false,
  listened: false,
  told: undefined,
  contextStray: false,
  commandStray: false,
  commandMissed: false,
  appliedWrong: false,
  givenUp: [],
  givenUpSent: false,
  lost: false,
}

function events(world: World): readonly BridgeEvent[] {
  const { bridge } = world
  const calls: BridgeEvent[] = [bridge.document, bridge.document - 1]
    .filter((document) => document >= 0)
    .flatMap((document) =>
      [1, 2].map((id) => ({
        type: "frameCall" as const,
        document,
        id,
        method: "issues.create",
        params: {},
      })),
    )
  return [
    ...calls,
    {
      type: "frameCall",
      document: bridge.document,
      id: 3,
      method: 7,
      params: {},
    },
    {
      type: "frameCall",
      document: bridge.document,
      id: 4,
      method: "issues.create",
      params: large,
    },
    ...[bridge.document, bridge.document - 1]
      .filter((document) => document >= 0)
      .flatMap((document) =>
        [1, 2].map((id) => ({ type: "callForgotten" as const, document, id })),
      ),
    { type: "sessionOpened" },
    { type: "sessionDropped" },
    { type: "sessionRefused", ended: false },
    { type: "sessionRefused", ended: true },
    { type: "sessionRefused", ended: false, allowsNothing: true },
    { type: "sessionClosed", ended: false },
    { type: "sessionClosed", ended: true },
    ...bridge.sent.map((call) => ({
      type: "answered" as const,
      call,
      answer: { kind: "result" as const, result: null },
    })),
    ...(bridge.document < 2 ? [{ type: "documentLeft" as const }] : []),
    ...[bridge.document, bridge.document - 1]
      .filter((document) => document >= 0)
      .map((document) => ({ type: "documentListening" as const, document })),
    ...["ch_abcdefgh27", "default", undefined].map((projectId) => ({
      type: "project" as const,
      projectId,
    })),
    ...["udid-1", undefined].map((at) => ({ type: "at" as const, at })),
    { type: "commandWaiting" },
  ]
}

function owed(state: BridgeState, event: BridgeEvent): readonly string[] {
  const held = [...state.waiting, ...state.sent].map(
    (call) => `${call.document}:${String(call.id)}`,
  )
  const asking =
    event.type === "frameCall" &&
    (typeof event.id === "string" || typeof event.id === "number") &&
    !held.includes(`${event.document}:${String(event.id)}`)
      ? [`${event.document}:${String(event.id)}`]
      : []
  return [...held, ...asking]
}

function advance(step: Step) {
  return (world: World, event: BridgeEvent): World => {
    const before = world.bridge
    const [bridge, effects] = step(before, event)
    const sends = effects.filter(
      (effect): effect is Extract<BridgeEffect, { kind: "send" }> =>
        effect.kind === "send",
    )
    const posts = effects.filter(
      (effect): effect is Extract<BridgeEffect, { kind: "post" }> =>
        effect.kind === "post",
    )
    const keys = posts.map((post) => `${post.document}:${post.id}`)
    const contexts = effects.filter(
      (effect): effect is Extract<BridgeEffect, { kind: "context" }> =>
        effect.kind === "context",
    )
    const commands = effects.filter(
      (effect): effect is Extract<BridgeEffect, { kind: "command" }> =>
        effect.kind === "command",
    )
    const left = event.type === "documentLeft"
    const named =
      event.type === "callForgotten" || event.type === "frameCall"
        ? `${event.document}:${String(event.id)}`
        : undefined
    const kept = left ? [] : world.givenUp.filter((key) => key !== named)
    const givenUp =
      event.type === "callForgotten" &&
      named !== undefined &&
      (world.givenUp.includes(named) ||
        before.waiting.some((call) => `${call.document}:${String(call.id)}` === named))
    const listened =
      !left &&
      (world.listened ||
        (event.type === "documentListening" && event.document === before.document))
    const told = left ? undefined : (contexts.at(-1)?.context ?? world.told)
    return {
      bridge,
      endedSeen:
        world.endedSeen ||
        (event.type === "sessionClosed" && event.ended && before.session === "open") ||
        (event.type === "sessionRefused" && event.ended && before.session === "opening"),
      staleSent:
        world.staleSent ||
        sends.some((send) => send.call.document !== before.document) ||
        (event.type === "frameCall" &&
          event.document !== before.document &&
          effects.length > 0),
      strayPost:
        world.strayPost || posts.some((post) => post.document !== before.document),
      sentAfterEnd:
        world.sentAfterEnd ||
        (world.endedSeen &&
          effects.some(
            (effect) => effect.kind === "send" || effect.kind === "openSession",
          )),
      doubleAnswer:
        world.doubleAnswer ||
        keys.some(
          (key, index) =>
            !owed(before, event).includes(key) || keys.indexOf(key) !== index,
        ),
      listened,
      told,
      contextStray:
        world.contextStray ||
        contexts.some((context) => context.document !== before.document || !listened),
      commandStray:
        world.commandStray ||
        commands.some(
          (command) =>
            command.document !== before.document ||
            !listened ||
            (world.told === undefined &&
              effects.indexOf(command) <
                effects.findIndex((effect) => effect.kind === "context")),
        ),
      commandMissed:
        world.commandMissed ||
        (listened &&
          commands.length === 0 &&
          (event.type === "commandWaiting" || !world.listened)),
      givenUp: givenUp ? [...kept, named].sort() : kept,
      givenUpSent:
        world.givenUpSent ||
        sends.some(({ call }) => kept.includes(`${call.document}:${String(call.id)}`)),
      lost:
        world.lost ||
        [...before.waiting, ...before.sent].some((call) => {
          const key = `${call.document}:${String(call.id)}`
          const wasSent = before.sent.includes(call)
          return (
            call.document === before.document &&
            ![...bridge.waiting, ...bridge.sent].some(
              (each) => `${each.document}:${String(each.id)}` === key,
            ) &&
            !keys.includes(key) &&
            !(left && !wasSent) &&
            !(event.type === "callForgotten" && named === key && !wasSent)
          )
        }),
      appliedWrong:
        world.appliedWrong ||
        posts.some(({ document, id, answer }) => {
          const wasSent =
            event.type !== "frameCall" &&
            before.sent.some((call) => call.document === document && call.id === id)
          return (
            answer.kind === "error" && answer.applied !== (wasSent ? "unknown" : "no")
          )
        }),
    }
  }
}

const invariants = [
  { name: "OnlyTheLiveDocumentIsHeard", check: (world: World) => !world.staleSent },
  { name: "AnsweredOnlyToTheLiveDocument", check: (world: World) => !world.strayPost },
  { name: "NothingSentOnceEnded", check: (world: World) => !world.sentAfterEnd },
  {
    name: "OnlyACallThatWasSentMayHaveHappened",
    check: (world: World) => !world.appliedWrong,
  },
  {
    name: "ACallGivenUpBeforeItWasSentIsNeverSent",
    check: (world: World) => !world.givenUpSent,
  },
  {
    name: "ACallLeavesOnlyAnsweredGivenUpOrWithItsDocument",
    check: (world: World) => !world.lost,
  },
  { name: "AnsweredOnlyWhenOwed", check: (world: World) => !world.doubleAnswer },
  {
    name: "NoneOwedWithoutASession",
    check: (world: World) =>
      world.bridge.session !== "none" ||
      (world.bridge.waiting.length === 0 && world.bridge.sent.length === 0),
  },
  {
    name: "SentOnlyOverAnOpenSession",
    check: (world: World) =>
      world.bridge.session === "open" || world.bridge.sent.length === 0,
  },
  {
    name: "OutstandingCallsStayWithinTheirBounds",
    check: (world: World) => {
      const held = [...world.bridge.waiting, ...world.bridge.sent]
      return (
        held.length <= limits.calls &&
        held.reduce((total, call) => total + call.bytes, 0) <= limits.bytes
      )
    },
  },
  {
    name: "ContextOnlyToAListeningDocument",
    check: (world: World) => !world.contextStray,
  },
  {
    name: "CommandOnlyAfterTheDocumentKnowsItsContext",
    check: (world: World) => !world.commandStray,
  },
  {
    name: "AWaitingCommandIsHandedOnceTheDocumentListens",
    check: (world: World) => !world.commandMissed,
  },
  {
    name: "AListeningDocumentKnowsItsContext",
    check: (world: World) =>
      !world.listened ||
      (world.told !== undefined &&
        world.told.view === shown.view &&
        world.told.place === shown.place &&
        world.told.projectId === world.bridge.projectId),
  },
]

function check(step: Step) {
  return checkReachable<World, BridgeEvent>({
    initial: start,
    actions: events,
    step: advance(step),
    key: (world) => JSON.stringify(world),
    invariants,
    maxStates: 200_000,
  })
}

describe("frame bridge (PLUGIN-003, PLUGIN-012, PLUGIN-015, APPPANE-005)", () => {
  it("holds every invariant in every reachable state", () => {
    const result = check(bridgeStep)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.ok).toBe(true)
    expect(result.visited).toBeGreaterThan(100)
  })

  const controls: readonly [string, string, Step][] = [
    [
      "a call from a document that has gone is sent",
      "OnlyTheLiveDocumentIsHeard",
      (state, event) =>
        bridgeStep(
          state,
          event.type === "frameCall" ? { ...event, document: state.document } : event,
        ),
    ],
    [
      "an answer reaches the document that replaced the caller",
      "AnsweredOnlyToTheLiveDocument",
      (state, event) =>
        event.type === "answered"
          ? [
              { ...state, sent: state.sent.filter((call) => call !== event.call) },
              [
                {
                  kind: "post",
                  document: event.call.document,
                  id: event.call.id,
                  answer: event.answer,
                },
              ],
            ]
          : bridgeStep(state, event),
    ],
    [
      "an ended app is opened again",
      "NothingSentOnceEnded",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [{ ...next, ended: false }, effects]
      },
    ],
    [
      "a repeated id is taken as a new call",
      "AnsweredOnlyWhenOwed",
      (state, event) =>
        event.type === "frameCall" &&
        state.session === "open" &&
        state.sent.length < state.limits.calls &&
        state.sent.reduce((total, call) => total + call.bytes, 15) <= state.limits.bytes
          ? [
              {
                ...state,
                sent: [
                  ...state.sent,
                  {
                    document: event.document,
                    id: event.id as number,
                    method: "issues.create",
                    params: {},
                    bytes: 15,
                  },
                ],
              },
              event.document === state.document && typeof event.method === "string"
                ? [
                    {
                      kind: "send",
                      call: {
                        document: event.document,
                        id: event.id as number,
                        method: event.method,
                        params: {},
                        bytes: 15,
                      },
                    },
                  ]
                : [],
            ]
          : bridgeStep(state, event),
    ],
    [
      "a closed session leaves its calls unanswered",
      "NoneOwedWithoutASession",
      (state, event) =>
        event.type === "sessionClosed" && state.session === "open"
          ? [{ ...state, session: "none" }, []]
          : bridgeStep(state, event),
    ],
    [
      "a call that was out when the session dropped is never answered",
      "ACallLeavesOnlyAnsweredGivenUpOrWithItsDocument",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [next, event.type === "sessionDropped" ? [] : effects]
      },
    ],
    [
      "a call that was out when the session dropped can be answered twice",
      "SentOnlyOverAnOpenSession",
      (state, event) =>
        event.type === "sessionDropped" && state.session === "open"
          ? [{ ...state, session: "opening" }, bridgeStep(state, event)[1]]
          : bridgeStep(state, event),
    ],
    ...(["no", "unknown"] as const).map((applied): [string, string, Step] => [
      `every refusal says ${applied}`,
      "OnlyACallThatWasSentMayHaveHappened",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [
          next,
          effects.map((effect) =>
            effect.kind === "post" && effect.answer.kind === "error"
              ? { ...effect, answer: { ...effect.answer, applied } }
              : effect,
          ),
        ]
      },
    ]),
    [
      "a call given up while it waits is kept",
      "ACallGivenUpBeforeItWasSentIsNeverSent",
      (state, event) =>
        event.type === "callForgotten" ? [state, []] : bridgeStep(state, event),
    ],
    ...(
      [
        [
          "giving one call up drops every waiting call",
          (state) => ({ ...state, waiting: [] }),
        ],
        [
          "a sent call is given up",
          (state, { id }) => ({
            ...state,
            waiting: state.waiting.filter((call) => call.id !== id),
            sent: state.sent.filter((call) => call.id !== id),
          }),
        ],
        [
          "a document that has gone gives up the live one's call",
          (state, { id }) => ({
            ...state,
            waiting: state.waiting.filter((call) => call.id !== id),
          }),
        ],
      ] satisfies [
        string,
        (
          state: BridgeState,
          event: Extract<BridgeEvent, { type: "callForgotten" }>,
        ) => BridgeState,
      ][]
    ).map(([says, forget]): [string, string, Step] => [
      says,
      "ACallLeavesOnlyAnsweredGivenUpOrWithItsDocument",
      (state, event) =>
        event.type === "callForgotten"
          ? [forget(state, event), []]
          : bridgeStep(state, event),
    ]),
    [
      "calls are held past the count",
      "OutstandingCallsStayWithinTheirBounds",
      (state, event) => {
        const [next, effects] = bridgeStep(
          { ...state, limits: { ...state.limits, calls: 99 } },
          event,
        )
        return [{ ...next, limits: state.limits }, effects]
      },
    ],
    [
      "calls are held past the bytes",
      "OutstandingCallsStayWithinTheirBounds",
      (state, event) => {
        const [next, effects] = bridgeStep(
          { ...state, limits: { ...state.limits, bytes: 1_000 } },
          event,
        )
        return [{ ...next, limits: state.limits }, effects]
      },
    ],
    [
      "the project is told before the document listens",
      "ContextOnlyToAListeningDocument",
      (state, event) =>
        event.type === "project" && event.projectId !== undefined && !state.listening
          ? [
              { ...state, projectId: event.projectId },
              [
                {
                  kind: "context",
                  document: state.document,
                  context: { ...shown, projectId: event.projectId },
                },
              ],
            ]
          : bridgeStep(state, event),
    ],
    [
      "a document that says it listens is not answered",
      "AListeningDocumentKnowsItsContext",
      (state, event) =>
        event.type === "documentListening" && event.document === state.document
          ? [
              { ...state, listening: true },
              bridgeStep(state, event)[1].filter((effect) => effect.kind !== "context"),
            ]
          : bridgeStep(state, event),
    ],
    [
      "a command is handed before the document listens",
      "CommandOnlyAfterTheDocumentKnowsItsContext",
      (state, event) =>
        event.type === "commandWaiting"
          ? [state, [{ kind: "command", document: state.document }]]
          : bridgeStep(state, event),
    ],
    [
      "a command is handed before the context",
      "CommandOnlyAfterTheDocumentKnowsItsContext",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [next, [...effects].reverse()]
      },
    ],
    [
      "a command that waited for the document is left waiting",
      "AWaitingCommandIsHandedOnceTheDocumentListens",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return event.type === "documentListening"
          ? [next, effects.filter((effect) => effect.kind !== "command")]
          : [next, effects]
      },
    ],
  ]

  it.each(controls)("catches a bridge where %s", (_name, invariant, step) => {
    const result = check(step)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe(invariant)
  })

  it("refuses a call that names no method and ignores one with no id", () => {
    const [, refused] = bridgeStep(openBridge("a", shown, limits), {
      type: "frameCall",
      document: 0,
      id: "x",
      method: "",
      params: {},
    })
    expect(refused).toEqual([
      {
        kind: "post",
        document: 0,
        id: "x",
        answer: { kind: "error", code: "invalid_request", applied: "no" },
      },
    ])
    expect(
      bridgeStep(openBridge("a", shown, limits), {
        type: "frameCall",
        document: 0,
        id: {},
        method: "issues.create",
        params: {},
      })[1],
    ).toEqual([])
  })

  it("counts a call's id and method against the held bytes", () => {
    const [same, refused] = bridgeStep(openBridge("a", shown, limits), {
      type: "frameCall",
      document: 0,
      id: "x".repeat(limits.bytes),
      method: "issues.create",
      params: {},
    })
    expect(same.waiting).toEqual([])
    expect(refused).toEqual([
      {
        kind: "post",
        document: 0,
        id: "x".repeat(limits.bytes),
        answer: { kind: "error", code: "too_many_requests", applied: "no" },
      },
    ])
    const [alsoSame] = bridgeStep(openBridge("a", shown, limits), {
      type: "frameCall",
      document: 0,
      id: 1,
      method: "m".repeat(limits.bytes),
      params: {},
    })
    expect(alsoSame.waiting).toEqual([])
  })

  it("refuses a call past either bound at once and holds nothing for it", () => {
    const call = (id: number, params: unknown): BridgeEvent => ({
      type: "frameCall",
      document: 0,
      id,
      method: "issues.create",
      params,
    })
    const [held] = bridgeStep(openBridge("a", shown, limits), call(1, {}))
    const [same, refused] = bridgeStep(held, call(2, large))
    expect(same).toBe(held)
    expect(refused).toEqual([
      {
        kind: "post",
        document: 0,
        id: 2,
        answer: { kind: "error", code: "too_many_requests", applied: "no" },
      },
    ])
    const [two] = bridgeStep(held, call(2, {}))
    expect(two.waiting).toHaveLength(2)
    const [full, past] = bridgeStep(two, call(5, {}))
    expect(full).toBe(two)
    expect(past).toEqual([
      {
        kind: "post",
        document: 0,
        id: 5,
        answer: { kind: "error", code: "too_many_requests", applied: "no" },
      },
    ])
  })
})
