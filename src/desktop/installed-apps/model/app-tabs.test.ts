import { describe, expect, it } from "vitest"
import { TabKind } from "@nessa/client/internal"
import { checkReachable } from "../../model/check-reachable"
import { refusalWords, tabAskOf, tabKinds, tabKindsOf, tabMethod } from "./app-tabs"
import {
  bridgeStep,
  openBridge,
  type BridgeAnswer,
  type BridgeEffect,
  type BridgeEvent,
  type BridgeState,
} from "./frame-bridge"

type Step = typeof bridgeStep

interface Ask {
  readonly document: number
  readonly id: number
}

interface World {
  readonly bridge: BridgeState
  readonly press: boolean
  readonly paid: readonly Ask[]
  readonly allowed: boolean
  readonly reconnecting: boolean
  readonly lost: readonly Ask[]
  readonly broken: readonly string[]
}

const start: World = {
  bridge: openBridge(
    "student-workspace",
    { view: "main", place: "sidebar" },
    { calls: 2, bytes: 1_000, follows: 1 },
  ),
  press: false,
  paid: [],
  allowed: false,
  reconnecting: false,
  lost: [],
  broken: [],
}

const page = { kind: "page", url: "https://example.com/" }
const yes: BridgeAnswer = { kind: "result", result: { opens: ["page"] } }
const answers: readonly BridgeAnswer[] = [
  yes,
  { kind: "result", result: {} },
  { kind: "error", code: "plugin_tabs_off", applied: "no" },
]

function events({ bridge }: World): readonly BridgeEvent[] {
  const documents = [bridge.document, bridge.document - 1].filter((each) => each >= 0)
  return [
    ...documents.flatMap((document): readonly BridgeEvent[] => [
      { type: "pressed", document },
      { type: "pressLapsed", document },
      ...[1, 2].map((id) => ({
        type: "frameCall" as const,
        document,
        id,
        method: tabMethod,
        params: page,
      })),
      ...[1, 2].map((id) => ({ type: "callForgotten" as const, document, id })),
    ]),
    { type: "tabsDrawn", drawn: !bridge.tabsDrawn },
    { type: "sessionOpened" },
    { type: "sessionDropped" },
    { type: "sessionRefused", ended: false },
    { type: "sessionClosed", ended: false },
    { type: "sessionClosed", ended: false, yields: true },
    { type: "sessionClosed", ended: false, unseen: true },
    { type: "sessionClosed", ended: true },
    ...bridge.sent.flatMap((call) =>
      answers.map((answer) => ({ type: "answered" as const, call, answer })),
    ),
    ...(bridge.document < 2 ? [{ type: "documentLeft" as const }] : []),
  ]
}

const is = (left: Ask) => (right: { readonly document: number; readonly id: unknown }) =>
  left.document === right.document && left.id === right.id

function advance(step: Step) {
  return (world: World, event: BridgeEvent): World => {
    const before = world.bridge
    const [bridge, effects] = step(before, event)
    const live = before.document
    const broken = new Set(world.broken)
    let { paid, press } = world
    let asked: Ask | undefined
    if (event.type === "pressed" && event.document === live) press = true
    if (event.type === "pressLapsed" && event.document === live) press = false
    if (event.type === "documentLeft") {
      if (!effects.some((effect) => effect.kind === "asksDropped"))
        broken.add("aLeftPageWaitsForNothing")
      press = false
      paid = []
    }
    if (event.type === "frameCall" && event.document === live) {
      const ask = { document: live, id: event.id as number }
      if (!paid.some(is(ask))) {
        if (press) {
          paid = [...paid, ask]
          press = false
        } else asked = ask
      }
    }
    if (event.type === "callForgotten" && event.document === live) {
      const ask = { document: live, id: event.id as number }
      if (before.waiting.some(is(ask))) paid = paid.filter((each) => !is(ask)(each))
    }
    const posts = effects.filter(
      (effect): effect is Extract<BridgeEffect, { kind: "post" }> =>
        effect.kind === "post",
    )
    const told = effects.filter((effect) => effect.kind === "tabRefused")
    const opened = effects.filter((effect) => effect.kind === "openTab")
    const settled = paid.filter((ask) => posts.some(is(ask)))
    const duplicate =
      event.type === "frameCall" &&
      world.paid.some(is({ document: event.document, id: event.id as number }))
    if (
      opened.length > 0 &&
      !(
        event.type === "answered" &&
        event.answer === yes &&
        opened.length === 1 &&
        world.paid.some(is(event.call as Ask))
      )
    )
      broken.add("opensOnlyOnYes")
    if (event.type === "answered" && event.answer === yes)
      if (world.paid.some(is(event.call as Ask)) && opened.length !== 1)
        broken.add("aYesOpens")
    const refused = duplicate
      ? []
      : posts.filter(
          (post) => post.answer.kind === "error" && settled.some((ask) => is(ask)(post)),
        )
    if (told.length !== refused.length) broken.add("personToldExactlyWhenPressed")
    if (asked && !posts.some(is(asked))) broken.add("noPressNoAsk")
    if (
      !duplicate &&
      event.type === "answered" &&
      paid.some(is(event.call as Ask)) &&
      posts.length !== 1
    )
      broken.add("everyAskAnswered")
    const closes = event.type === "sessionClosed" || event.type === "sessionDropped"
    const comesBack =
      event.type === "sessionDropped" ||
      (event.type === "sessionClosed" && !event.ended && !event.yields && !event.unseen)
    const out = closes && before.session === "open" ? before.sent : []
    let { lost } = world
    for (const ask of world.paid.filter((each) => out.some(is(each)))) {
      const again = comesBack && !lost.some(is(ask))
      if (again === posts.some(is(ask))) broken.add("askedOnceMore")
      if (again) lost = [...lost, ask]
    }
    lost = lost.filter(
      (ask) => paid.some(is(ask)) && (duplicate || !settled.some(is(ask))),
    )
    let { allowed } = world
    for (const effect of effects) {
      if (effect.kind === "openTab") allowed = true
      if (effect.kind === "tabsEnded") allowed = false
    }
    const reconnecting =
      bridge.session === "opening" &&
      (world.reconnecting || event.type === "sessionDropped")
    if (allowed && bridge.session !== "open" && !reconnecting)
      broken.add("openingsEndWithTheirSession")
    return {
      bridge,
      press,
      allowed,
      reconnecting,
      lost,
      paid: duplicate ? paid : paid.filter((ask) => !settled.includes(ask)),
      broken: [...broken].sort(),
    }
  }
}

const held = ({ bridge }: World) =>
  [...bridge.waiting, ...bridge.sent].filter((call) => call.document === bridge.document)

const invariants = [
  ...[
    "opensOnlyOnYes",
    "aYesOpens",
    "personToldExactlyWhenPressed",
    "noPressNoAsk",
    "everyAskAnswered",
    "openingsEndWithTheirSession",
    "askedOnceMore",
  ].map((name) => ({ name, check: (world: World) => !world.broken.includes(name) })),
  {
    name: "heldIsOwed",
    check: (world: World) =>
      held(world).length === world.paid.length &&
      world.paid.every((ask) => held(world).some(is(ask))),
  },
  {
    name: "pressIsKept",
    check: (world: World) => world.bridge.pressed === world.press,
  },
]

const check = (step: Step) =>
  checkReachable<World, BridgeEvent>({
    initial: start,
    actions: events,
    step: advance(step),
    invariants,
    maxStates: 200_000,
  })

describe("tabs an app opens", () => {
  it("[APPTAB-002|property] [APPTAB-005|property] [APPTAB-008|property] holds in every reachable state", () => {
    const result = check(bridgeStep)
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(100)
  })

  const controls: readonly [string, string, Step][] = [
    [
      "opens before the gateway has answered",
      "opensOnlyOnYes",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [
          next,
          effects.flatMap((effect): readonly BridgeEffect[] =>
            effect.kind === "send" && effect.call.tab
              ? [effect, { kind: "openTab", tab: effect.call.tab, opens: ["page"] }]
              : [effect],
          ),
        ]
      },
    ],
    [
      "opens for a page that has gone",
      "opensOnlyOnYes",
      (state, event) =>
        event.type === "answered" &&
        event.answer === yes &&
        event.call.tab &&
        state.sent.includes(event.call)
          ? [
              {
                ...state,
                sent: state.sent.filter((call) => call !== event.call),
              },
              [
                {
                  kind: "post",
                  document: event.call.document,
                  id: event.call.id,
                  answer: event.answer,
                },
                { kind: "openTab", tab: event.call.tab, opens: ["page"] },
              ],
            ]
          : bridgeStep(state, event),
    ],
    [
      "keeps a press after it was used",
      "pressIsKept",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [
          event.type === "frameCall" ? { ...next, pressed: state.pressed } : next,
          effects,
        ]
      },
    ],
    [
      "keeps a press past its time",
      "pressIsKept",
      (state, event) =>
        event.type === "pressLapsed" ? [state, []] : bridgeStep(state, event),
    ],
    [
      "asks without a press",
      "noPressNoAsk",
      (state, event) =>
        bridgeStep(
          event.type === "frameCall"
            ? { ...state, pressed: true, tabsDrawn: true }
            : state,
          event,
        ),
    ],
    [
      "refuses without telling the person",
      "personToldExactlyWhenPressed",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [next, effects.filter((effect) => effect.kind !== "tabRefused")]
      },
    ],
    [
      "keeps what it may open after its session ended",
      "openingsEndWithTheirSession",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [next, effects.filter((effect) => effect.kind !== "tabsEnded")]
      },
    ],
    [
      "keeps what it may open after its session failed to reconnect",
      "openingsEndWithTheirSession",
      (state, event) => {
        const [next, effects] = bridgeStep(state, event)
        return [
          next,
          event.type === "sessionRefused"
            ? effects.filter((effect) => effect.kind !== "tabsEnded")
            : effects,
        ]
      },
    ],
    [
      "asks again every time its session closes",
      "askedOnceMore",
      (state, event) => {
        const first = state.sent.map(({ again: _, ...call }) => call)
        return bridgeStep(
          event.type === "sessionClosed" ? { ...state, sent: first } : state,
          event,
        )
      },
    ],
    [
      "gives an ask up when its session closes",
      "askedOnceMore",
      (state, event) =>
        bridgeStep(
          event.type === "sessionClosed"
            ? { ...state, sent: state.sent.map((call) => ({ ...call, again: true })) }
            : state,
          event,
        ),
    ],
    [
      "takes an answer it can't read for a yes",
      "opensOnlyOnYes",
      (state, event) =>
        bridgeStep(
          state,
          event.type === "answered" && event.answer.kind === "result"
            ? { ...event, answer: yes }
            : event,
        ),
    ],
  ]

  it.each(controls)("catches a bridge that %s", (_name, invariant, step) => {
    const result = check(step)
    expect(result.ok).toBe(false)
    expect(result.violation?.invariant).toBe(invariant)
  })
})

describe("an ask whose session closed", () => {
  const run = (state: BridgeState, ...events: readonly BridgeEvent[]) =>
    events.reduce<readonly [BridgeState, readonly BridgeEffect[]]>(
      ([at], event) => bridgeStep(at, event),
      [state, []],
    )
  const out = () =>
    run(
      { ...start.bridge, tabsDrawn: true },
      { type: "pressed", document: 0 },
      { type: "frameCall", document: 0, id: 1, method: tabMethod, params: page },
      { type: "sessionOpened" },
    )[0]
  const opens = (effects: readonly BridgeEffect[]) =>
    effects.filter((effect) => effect.kind === "openTab").length

  it("[APPTAB-008|test|asked-once-more] opens the tab on the next session's yes", () => {
    const [closed, effects] = run(out(), { type: "sessionClosed", ended: false })
    expect(effects).toEqual([{ kind: "tabsEnded" }, { kind: "openSession" }])
    const [again, sends] = run(closed, { type: "sessionOpened" })
    expect(sends.map((effect) => effect.kind)).toEqual(["send"])
    const call = again.sent[0]!
    expect(opens(run(again, { type: "answered", call, answer: yes })[1])).toBe(1)
  })

  it("[APPTAB-008|test|second-loss-refused] refuses it when the next session closes too", () => {
    const [last, effects] = run(
      out(),
      { type: "sessionClosed", ended: false },
      { type: "sessionOpened" },
      { type: "sessionClosed", ended: false },
    )
    expect(last.session).toBe("none")
    expect(effects).toContainEqual({ kind: "tabRefused", code: "app_session_closed" })
  })

  it("[APPTAB-008|test|page-behind-refused] leaves the session with the window that took it when the page is behind another", () => {
    const taken = { type: "sessionClosed", ended: false, unseen: true } as const
    const [closed, effects] = run(out(), taken)
    expect(closed.session).toBe("none")
    expect(effects).toContainEqual({ kind: "tabRefused", code: "app_session_closed" })
    expect(effects).not.toContainEqual({ kind: "openSession" })
  })

  it("[APPTAB-008|test|late-answer-ignored] opens nothing on a late answer to the first ask", () => {
    const asked = out()
    const call = asked.sent[0]!
    const [again] = run(asked, { type: "sessionDropped" }, { type: "sessionOpened" })
    const [after, effects] = run(again, { type: "answered", call, answer: yes })
    expect(effects).toEqual([])
    expect(after).toBe(again)
  })
})

describe("what an app may ask for", () => {
  it.each(["browser", "terminal", "artifacts", "sessions", "newSession"])(
    "reads %s, which names nothing more",
    (kind) => {
      expect(tabAskOf({ kind })).toEqual({ kind })
      expect(tabAskOf({ kind, sessionId: "c1" })).toBeUndefined()
      expect(tabAskOf({ kind, url: "https://a.test/" })).toBeUndefined()
    },
  )

  it("reads what each kind names, and nothing else", () => {
    expect(tabAskOf(page)).toEqual(page)
    const artifact = { kind: "artifact", sessionId: "c1", artifactId: "a1" }
    expect(tabAskOf(artifact)).toEqual(artifact)
    const view = { kind: "view", at: "one", title: "One" }
    expect(tabAskOf(view)).toEqual(view)
    expect(tabAskOf({ kind: "session", sessionId: "c1" })).toEqual({
      kind: "session",
      sessionId: "c1",
    })
    for (const params of [
      undefined,
      {},
      { kind: "settings" },
      { kind: "page" },
      { kind: "page", url: "javascript:alert(1)" },
      { kind: "page", url: "file:///etc/passwd" },
      { kind: "page", url: "https://user:secret@example.com/" },
      { kind: "page", url: "https://example.com/", sessionId: "c1" },
      { kind: "session", sessionId: "" },
      { kind: "session", sessionId: "c1", artifactId: "a1" },
      { kind: "page", url: "https://example.com/", artifactId: "a1" },
      { kind: "view", at: "one" },
      { kind: "view", at: "", title: "One" },
      { kind: "view", at: "one", title: "One", url: "https://a.test/" },
      { kind: "artifact", artifactId: "a1" },
      { kind: "artifact", sessionId: "c1" },
      { kind: "artifact", sessionId: "c1", artifactId: "a1", url: "https://a.test/" },
      { kind: "page", url: "https://example.com/", front: true },
    ])
      expect(tabAskOf(params)).toBeUndefined()
  })

  it("knows every kind the gateway can name", () => {
    expect(tabKinds).toEqual(Object.values(TabKind))
  })

  it("keeps only the kinds it knows from an answer", () => {
    expect(tabKindsOf({ opens: ["session", "settings", "page"] })).toEqual([
      "page",
      "session",
    ])
    expect(tabKindsOf({ opens: [] })).toEqual([])
    for (const result of [null, undefined, {}, { opens: "page" }])
      expect(tabKindsOf(result)).toBeUndefined()
  })

  it("[APPTAB-003|person-told-why] has its own words for each reason", () => {
    const details = [
      "plugin_tabs_off",
      "plugin_tab_not_its_own",
      "app_tabs_not_drawn",
      "app_unavailable",
      "busy",
    ].map((code) => refusalWords("Study", code).detail)
    expect(new Set(details).size).toBe(details.length)
    expect(refusalWords("Study", "plugin_tabs_off").title).toBe(
      "Study couldn’t open a tab",
    )
  })
})
