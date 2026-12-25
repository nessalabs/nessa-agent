import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  bridgeStep,
  openBridge,
  type BridgeEffect,
  type BridgeEvent,
  type BridgeLimits,
  type BridgeState,
} from "./frame-bridge"
import { followLimits, followNameOf } from "./frame-follows"

const limits: BridgeLimits = {
  calls: 1,
  bytes: 4_000,
  follows: 2,
  following: { unheard: 1, kept: 1, keptBytes: 100 },
}

type Step = typeof bridgeStep

interface World {
  readonly bridge: BridgeState
  readonly standing: readonly string[]
  readonly atGateway: readonly string[]
  readonly wrong: readonly string[]
}

const start: World = {
  bridge: openBridge("notes", { view: "main", place: "pane" }, limits),
  standing: [],
  atGateway: [],
  wrong: [],
}

const names = ["a", "b", "c"]

const ask = (document: number, name: string): BridgeEvent => ({
  type: "frameCall",
  document,
  id: name,
  method: "records.follow",
  params: { followId: name },
  follows: true,
})

const stop = (document: number, name: string): BridgeEvent => ({
  type: "frameCall",
  document,
  id: `stop-${name}`,
  method: "follows.stop",
  params: { followId: name },
})

const change = (document: number, name: string, ended = false): BridgeEvent => ({
  type: "followTold",
  document,
  told: { name, ended, payload: ended ? { again: false } : { change: 1 } },
})

function events({ bridge, standing, atGateway }: World): readonly BridgeEvent[] {
  const { document } = bridge
  const old = document - 1
  return [
    ...names
      .filter((name) => !standing.includes(name))
      .map((name) => ask(document, name)),
    ...names.map((name) => stop(document, name)),
    ...standing.map((id) => ({ type: "callForgotten" as const, document, id })),
    {
      type: "frameCall",
      document,
      id: "call",
      method: "records.list",
      params: {},
    },
    { type: "sessionOpened" },
    { type: "sessionDropped" },
    { type: "sessionRefused", ended: false },
    { type: "sessionRefused", ended: false, yields: true },
    { type: "sessionClosed", ended: false, yields: false },
    { type: "sessionClosed", ended: false, yields: true },
    { type: "sessionClosed", ended: true, yields: false },
    { type: "attended" },
    ...bridge.sent.flatMap((call) =>
      [
        { kind: "result" as const, result: {} },
        { kind: "error" as const, code: "not_allowed", applied: "no" as const },
        { kind: "error" as const, code: "unavailable", applied: "unknown" as const },
      ].map((answer) => ({ type: "answered" as const, call, answer })),
    ),
    ...atGateway.flatMap((key) => {
      const [at, name] = key.split(":") as [string, string]
      const unanswered = bridge.sent.some(
        (call) => call.follow === name && call.document === Number(at),
      )
      if (unanswered) return []
      return [change(Number(at), name), change(Number(at), name, true)]
    }),
    ...(old >= 0 ? [change(old, "a")] : []),
    { type: "followHeard", document },
    ...(document < 1 ? [{ type: "documentLeft" as const }] : []),
  ]
}

const is =
  <Kind extends BridgeEffect["kind"]>(kind: Kind) =>
  (effect: BridgeEffect): effect is Extract<BridgeEffect, { kind: Kind }> =>
    effect.kind === kind

const less = (all: readonly string[], gone: readonly string[]) =>
  all.filter((each) => !gone.includes(each))

function advance(step: Step) {
  return (world: World, event: BridgeEvent): World => {
    const before = world.bridge
    const [bridge, effects] = step(before, event)
    const wrong = new Set(world.wrong)
    const key = (name: string) => `${before.document}:${name}`

    const downs =
      before.session === "open" &&
      (event.type === "sessionDropped" || event.type === "sessionClosed")
    const answered = event.type === "answered" ? event : undefined
    const endedThere = [
      ...(event.type === "followTold" && event.told.ended
        ? [`${event.document}:${event.told.name}`]
        : []),
      ...(answered?.call.follow !== undefined &&
      answered.answer.kind === "error" &&
      answered.answer.applied === "no"
        ? [`${answered.call.document}:${answered.call.follow}`]
        : []),
    ]
    const sent = effects
      .filter(is("send"))
      .flatMap(({ call }) =>
        call.follow === undefined ? [] : [`${call.document}:${call.follow}`],
      )
    const stopped = effects
      .filter(is("stopFollow"))
      .map(({ document, name }) => `${document}:${name}`)
    const atGateway = less(
      downs ? [] : [...less(world.atGateway, endedThere), ...sent],
      stopped,
    )

    const asked =
      event.type === "frameCall" && event.method === "records.follow"
        ? [String(event.id)]
        : []
    let standing = [...world.standing, ...asked]
    if (event.type === "documentLeft") standing = []
    if (event.type === "frameCall" && event.method === "follows.stop")
      standing = less(standing, [String(event.id).slice("stop-".length)])
    if (
      event.type === "callForgotten" &&
      before.waiting.some(({ id }) => id === event.id)
    )
      standing = less(standing, [String(event.id)])
    for (const effect of effects) {
      if (effect.kind === "post") {
        if (effect.document !== before.document) wrong.add("strayPost")
        if (
          names.includes(String(effect.id)) &&
          effect.answer.kind === "error" &&
          effect.answer.applied === "no"
        )
          standing = less(standing, [String(effect.id)])
      }
      if (effect.kind === "follow") {
        if (effect.document !== before.document) wrong.add("strayPost")
        if (!standing.includes(effect.told.name)) wrong.add("toldAfterItsEnd")
        if (effect.told.ended) standing = less(standing, [effect.told.name])
      }
    }
    if (
      effects.some(is("openSession")) &&
      before.yielded &&
      event.type !== "attended" &&
      !(event.type === "frameCall" && event.method === "records.list")
    )
      wrong.add("openedUnasked")
    if (
      downs &&
      before.follows.open.some(({ name }) =>
        bridge.follows.open.some((each) => each.name === name),
      )
    )
      wrong.add("survivedItsSession")
    if (
      effects
        .filter(is("stopFollow"))
        .some(({ name }) => !world.atGateway.includes(key(name)))
    )
      wrong.add("stoppedNothing")
    return {
      bridge,
      standing: [...new Set(standing)].sort(),
      atGateway: [...new Set(atGateway)].sort(),
      wrong: [...wrong].sort(),
    }
  }
}

const never = (name: string, wrong: string) => ({
  name,
  check: (world: World) => !world.wrong.includes(wrong),
})

const invariants = [
  never("NothingIsToldAfterItsEnd", "toldAfterItsEnd"),
  never("OnlyTheLiveDocumentIsTold", "strayPost"),
  never("AYieldedPageOpensNoSessionToFollow", "openedUnasked"),
  never("NoFollowOutlivesItsSession", "survivedItsSession"),
  never("OnlyWhatIsServedIsStopped", "stoppedNothing"),
  {
    name: "WhatTheGatewayServesIsWhatThePageFollows",
    check: ({ bridge, atGateway }: World) =>
      atGateway.every((key) =>
        bridge.follows.open.some(({ name }) => key === `${bridge.document}:${name}`),
      ),
  },
  {
    name: "EveryFollowIsServedOrToldItsEnd",
    check: ({ bridge, standing }: World) =>
      standing.every(
        (name) =>
          bridge.follows.open.some((each) => each.name === name) ||
          bridge.follows.kept.some(({ told }) => told.name === name && told.ended),
      ),
  },
  {
    name: "FollowsStayWithinTheirBounds",
    check: ({ bridge: { follows } }: World) =>
      follows.open.length + follows.kept.filter(({ told }) => told.ended).length <= 2 &&
      follows.unheard <= 1 &&
      follows.kept.filter(({ told }) => !told.ended).length <= 1,
  },
  {
    name: "NothingIsKeptWhileThePageKeepsUp",
    check: ({ bridge: { follows } }: World) =>
      follows.kept.length === 0 || follows.unheard === 1,
  },
  {
    name: "OnlyAFollowWaitsWithoutASession",
    check: ({ bridge }: World) =>
      bridge.session !== "none" ||
      (bridge.sent.length === 0 &&
        (bridge.waiting.length === 0 ||
          (bridge.yielded && bridge.waiting.every((call) => call.follow !== undefined)))),
  },
]

const check = (step: Step) =>
  checkReachable<World, BridgeEvent>({
    initial: start,
    actions: events,
    step: advance(step),
    key: (world) => JSON.stringify(world),
    invariants,
    maxStates: 150_000,
  })

describe("what a page follows, through its window (PAGECLIENT-011)", () => {
  it("[PAGECLIENT-011|model|follows-in-every-order] holds every rule in every order", () => {
    const result = check(bridgeStep)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(1_000)
  })

  const broken: readonly [string, string, Step][] = [
    [
      "a page that left keeps its follows at the gateway",
      "WhatTheGatewayServesIsWhatThePageFollows",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return event.type === "documentLeft"
          ? [next, effects.filter((effect) => effect.kind !== "stopFollow")]
          : [next, effects]
      },
    ],
    [
      "a dropped session tells no follow",
      "EveryFollowIsServedOrToldItsEnd",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return event.type === "sessionDropped"
          ? [next, effects.filter((effect) => effect.kind !== "follow")]
          : [next, effects]
      },
    ],
    [
      "an answer that may have been lost leaves its follow open",
      "WhatTheGatewayServesIsWhatThePageFollows",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return event.type === "answered"
          ? [next, effects.filter((effect) => effect.kind !== "stopFollow")]
          : [next, effects]
      },
    ],
    [
      "a yielded page takes the session back by itself",
      "AYieldedPageOpensNoSessionToFollow",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return state.yielded && next.waiting.length > 0 && next.session === "none"
          ? [{ ...next, session: "opening" }, [...effects, { kind: "openSession" }]]
          : [next, effects]
      },
    ],
    [
      "a slow page is posted everything",
      "FollowsStayWithinTheirBounds",
      (state, event) => {
        const { unheard, kept, keptBytes } = limits.following ?? followLimits
        const [next, effects] = bridgeStep(
          {
            ...state,
            limits: {
              ...limits,
              following: { unheard: unheard + 1, kept, keptBytes },
            },
          },
          event,
        )
        return [{ ...next, limits }, effects]
      },
    ],
    [
      "a change of a stopped follow is still told",
      "NothingIsToldAfterItsEnd",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return event.type === "frameCall" && event.method === "follows.stop"
          ? [{ ...next, follows: { ...next.follows, kept: state.follows.kept } }, effects]
          : [next, effects]
      },
    ],
  ]

  it.each(broken)("catches a window where %s", (_says, invariant, step) => {
    expect(check(step).violation?.invariant).toBe(invariant)
  })

  it("follows only under a short plain name", () => {
    expect(followNameOf({ followId: "f12" })).toBe("f12")
    for (const followId of ["", "a.b", "x".repeat(17), 7, undefined])
      expect(followNameOf({ followId })).toBeUndefined()
  })

  it("counts follows apart from calls", () => {
    const [one] = bridgeStep(start.bridge, ask(0, "a"))
    const [two, effects] = bridgeStep(one, {
      type: "frameCall",
      document: 0,
      id: "call",
      method: "records.list",
      params: {},
    })
    expect(effects).toEqual([])
    expect(two.waiting).toHaveLength(2)
    const [three] = bridgeStep(two, ask(0, "b"))
    const [same, refused] = bridgeStep(three, ask(0, "c"))
    expect(same).toBe(three)
    expect(refused).toMatchObject([{ answer: { code: "follow_limit_reached" } }])
  })
})
