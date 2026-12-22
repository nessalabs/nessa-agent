import { describe, expect, it } from "vitest"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import {
  deliveryStep,
  FIRST_WAIT_MS,
  LONGEST_WAIT_MS,
  newDelivery,
  SAVE_BYTES,
  type Delivery,
  type DeliveryEffect,
  type DeliveryEvent,
  type Said,
  type SaveFailure,
  type Step,
  type Timer,
} from "./delivery"

type Stepper = (state: Delivery, event: DeliveryEvent) => Step

type Flying =
  | { is: "join"; round: number }
  | { is: "read"; round: number; live: string; writer: number; state: number[] }
  | { is: "save"; round: number; live: string; ids: number[] }
  | { is: "answer"; event: DeliveryEvent }
  | { is: "event"; live: string; event: DeliveryEvent }
  | { is: "timer"; timer: Timer; round: number }

interface World {
  desk: Delivery
  log: number[]
  open: string[]
  joins: number
  flying: Flying[]
  view: number[]
  typed: number[]
  lost: number[]
  others: number
  faults: number
  refusals: number
  gone: boolean
  left: boolean
  ended: boolean
  broken: string
}

const mine = [1, 2]
const theirs = [8, 9]

const start = (faults: number, refusals: number): World => ({
  desk: newDelivery,
  log: [7],
  open: [],
  joins: 0,
  flying: [],
  view: [],
  typed: [],
  lost: [],
  others: 0,
  faults,
  refusals,
  gone: false,
  left: false,
  ended: false,
  broken: "",
})

const ids = (updates: readonly Uint8Array[]) => updates.flatMap((one) => [...one])

function hear(world: World, said: Said): World {
  if ((world.left && said.say !== "not_saved") || world.ended)
    return { ...world, broken: "told after the end" }
  switch (said.say) {
    case "joined": {
      const { update, startOver } = said.joined
      const kept = startOver ? [] : world.view
      return { ...world, view: [...new Set([...kept, ...update])] }
    }
    case "changed":
      return { ...world, view: [...new Set([...world.view, ...said.update])] }
    case "not_saved":
      return {
        ...world,
        lost: world.typed.filter((id) => !world.log.includes(id)),
      }
    case "ended":
      return { ...world, ended: true }
    default:
      return world
  }
}

function perform(world: World, effect: DeliveryEffect): World {
  const fly = (flying: Flying) => ({ ...world, flying: [...world.flying, flying] })
  switch (effect.do) {
    case "join":
      return fly({ is: "join", round: effect.round })
    case "save": {
      const busy = world.flying.some(
        (one) => one.is === "save" && one.live === effect.liveId,
      )
      const next = fly({
        is: "save",
        round: effect.round,
        live: effect.liveId,
        ids: ids(effect.updates),
      })
      return busy ? { ...next, broken: "two saves at once" } : next
    }
    case "leave":
      return { ...world, open: world.open.filter((live) => live !== effect.liveId) }
    case "wait": {
      if (effect.timer === "steady") return world
      const flying = world.flying.filter(
        (one) => one.is !== "timer" || one.timer !== effect.timer,
      )
      const { timer, round } = effect
      return { ...world, flying: [...flying, { is: "timer", timer, round }] }
    }
    case "tell":
      return hear(world, effect.said)
  }
}

const at = (step: Stepper) => (world: World, event: DeliveryEvent) => {
  const [desk, effects] = step(world.desk, event)
  return effects.reduce(perform, { ...world, desk })
}

const show = (world: World, id: number, seq: number, except?: string): Flying[] =>
  world.open
    .filter((live) => live !== except)
    .map((live) => ({
      is: "event",
      live,
      event: { type: "changed", liveId: live, seq, data: Uint8Array.of(id), more: false },
    }))

const closing = (world: World, reason: "again" | "deleted" = "again"): World => ({
  ...world,
  open: [],
  flying: [
    ...world.flying,
    ...world.open.map((live): Flying => {
      const event: DeliveryEvent = { type: "over", liveId: live, reason }
      return { is: "event", live, event }
    }),
  ],
})

function actions(world: World): string[] {
  if (world.broken) return []
  const next: string[] = []
  if (!world.left && !world.ended && world.view.length > 0 && world.typed.length < 2)
    next.push("type")
  if (!world.left && !world.ended) next.push("leave")
  if (world.others < 1) next.push("other")
  if (!world.desk.linked) next.push("link")
  if (world.faults > 0)
    next.push(
      "reload",
      ...(world.gone ? [] : ["delete"]),
      ...(world.desk.linked ? ["unlink"] : []),
    )
  const heard = new Set<string>()
  world.flying.forEach((one, index) => {
    if (one.is === "event") {
      if (heard.has(one.live)) return
      heard.add(one.live)
    }
    next.push(`${index}`)
    if (one.is === "save" && world.open.includes(one.live)) {
      if (world.faults > 0) next.push(`${index} unanswered`, `${index} failed`)
      if (world.refusals > 0)
        next.push(
          ...["too_large", "missing", "read_only"].map((why) => `${index} ${why}`),
        )
      if (one.ids.length > 1) next.push(`${index} apart`)
    }
  })
  return next
}

const stepWorld =
  (step: Stepper) =>
  (world: World, action: string): World | undefined => {
    const on = at(step)
    switch (action) {
      case "type": {
        const id = mine[world.typed.length]!
        const typed = {
          ...world,
          typed: [...world.typed, id],
          view: [...world.view, id],
        }
        return on(typed, { type: "typed", data: Uint8Array.of(id) })
      }
      case "leave":
        return on({ ...world, left: true }, { type: "left" })
      case "other": {
        const id = theirs[world.others]!
        const log = [...world.log, id]
        const flying = [...world.flying, ...show(world, id, log.length)]
        return { ...world, log, flying, others: world.others + 1 }
      }
      case "link":
        return on(world, { type: "linked" })
      case "unlink": {
        const cut = {
          ...world,
          faults: world.faults - 1,
          open: [],
          flying: world.flying.filter((one) => one.is === "timer"),
        }
        return on(cut, { type: "unlinked" })
      }
      case "delete":
        return closing({ ...world, faults: world.faults - 1, gone: true }, "deleted")
      case "reload":
        return closing({ ...world, faults: world.faults - 1 })
    }
    const [index, outcome] = action.split(" ")
    const one = world.flying[Number(index)]!
    const rest = {
      ...world,
      flying: world.flying.filter((_, at) => at !== Number(index)),
    }
    switch (one.is) {
      case "join": {
        if (world.gone) {
          return on(rest, { type: "join_failed", round: one.round, why: "no_access" })
        }
        const live = `live-${world.joins}`
        const opened: World = {
          ...rest,
          joins: world.joins + 1,
          open: [...world.open, live],
          flying: [
            ...rest.flying,
            {
              is: "read",
              round: one.round,
              live,
              writer: world.joins,
              state: [...world.log],
            },
          ],
        }
        return on(opened, { type: "opened", round: one.round, liveId: live })
      }
      case "read": {
        if (!world.open.includes(one.live)) {
          return on(rest, { type: "join_failed", round: one.round, why: "later" })
        }
        const opened = {
          writer: one.writer,
          canWrite: true,
          head: one.state.length,
          state: Uint8Array.from(one.state),
        }
        return on(rest, { type: "joined", round: one.round, opened })
      }
      case "save": {
        const { round, live } = one
        const fails = (why: SaveFailure): Flying => ({
          is: "answer",
          event: { type: "save_failed", round, why },
        })
        const answer = (world: World, flying: Flying): World => ({
          ...world,
          flying: [...world.flying, flying],
        })
        if (!world.open.includes(live)) return answer(rest, fails("again"))
        if (
          outcome === "too_large" ||
          outcome === "missing" ||
          outcome === "read_only" ||
          outcome === "apart"
        ) {
          return answer({ ...rest, refusals: world.refusals - 1 }, fails(outcome))
        }
        if (outcome === "failed") {
          return answer(closing({ ...rest, faults: world.faults - 1 }), fails("again"))
        }
        const fresh = one.ids.filter((id) => !world.log.includes(id))
        const log = [...world.log, ...fresh]
        const seq = fresh.length > 0 ? world.log.length + 1 : undefined
        const landed = { ...rest, log: seq === undefined ? world.log : log }
        if (outcome === "unanswered") {
          return answer({ ...landed, faults: world.faults - 1 }, fails("again"))
        }
        return answer(landed, { is: "answer", event: { type: "saved", round, seq } })
      }
      case "answer":
      case "event":
        return on(rest, one.event)
      case "timer":
        return on(rest, { type: "timer", timer: one.timer, round: one.round })
    }
  }

const invariants: Invariant<World>[] = [
  {
    name: "TypingIsKept",
    check: ({ desk, log, typed, lost }) => {
      const held = [...log, ...lost, ...ids(desk.unsaved)]
      return typed.every((id) => held.includes(id))
    },
  },
  {
    name: "SavedInOrder",
    check: ({ log, lost }) => !log.includes(2) || log.includes(1) || lost.includes(1),
  },
  { name: "NothingBroken", check: ({ broken }) => broken === "" },
  {
    name: "EndsTheSame",
    check: (world) => {
      const { desk, flying, log, view } = world
      const still = flying.every((one) => one.is === "timer" && one.timer !== "gap")
      if (world.left || desk.phase.at !== "together" || !still) return true
      return (
        desk.unsaved.length === 0 && [...view].sort().join() === [...log].sort().join()
      )
    },
  },
  {
    name: "LeavesOnceSaved",
    check: ({ left, desk }) =>
      !left || desk.phase.at !== "together" || desk.unsaved.length > 0,
  },
  {
    name: "NeverStuck",
    check: ({ desk, flying }) => {
      const { at } = desk.phase
      if (at === "ended" || at === "together" || !desk.linked) return true
      return flying.some(
        (one) =>
          ((one.is === "join" || one.is === "read" || one.is === "timer") &&
            one.round === desk.round) ||
          one.is === "event",
      )
    },
  },
  {
    name: "LeavesNothingOpen",
    check: ({ desk, open, flying }) =>
      desk.phase.at !== "ended" ||
      open.length === 0 ||
      flying.some(({ is }) => is === "event" || is === "read"),
  },
]

const key = ({ desk, ...world }: World) =>
  JSON.stringify([world, desk], (name, value: unknown) =>
    name === "tries"
      ? Math.min(value as number, 1)
      : value instanceof Uint8Array
        ? [...value]
        : value,
  )

const explore = (step: Stepper, faults: number, refusals: number) =>
  checkReachable({
    initial: start(faults, refusals),
    actions,
    step: stepWorld(step),
    key,
    invariants,
    maxStates: 400_000,
  })

describe("[DOCWIRE-001|test|every-order] a document's delivery in every order", () => {
  it.each([
    ["one fault", 1, 0],
    ["one refusal", 0, 1],
    ["a fault and a refusal", 1, 1],
    ["two refusals", 0, 2],
  ])(
    "keeps every rule with %s",
    (_, faults, refusals) => {
      const result = explore(deliveryStep, faults, refusals)
      expect(result.violation?.path).toBeUndefined()
      expect(result.truncated).toBe(false)
      expect(result.visited).toBeGreaterThan(100)
    },
    60_000,
  )

  const mistakes: [string, string, Stepper][] = [
    [
      "forgets what was on its way when the document ends",
      "TypingIsKept",
      (state, event) => {
        const [next, effects] = deliveryStep(state, event)
        const dropped = next.round > state.round && state.phase.at === "together"
        return [dropped ? { ...next, unsaved: [] } : next, effects]
      },
    ],
    [
      "takes an answer from an earlier join",
      "TypingIsKept",
      (state, event) =>
        deliveryStep(
          state,
          event.type === "saved" ? { ...event, round: state.round } : event,
        ),
    ],
    [
      "never misses a change",
      "EndsTheSame",
      (state, event) =>
        event.type === "changed" && state.phase.at === "reading"
          ? [state, []]
          : deliveryStep(state, event),
    ],
    [
      "leaves without its last typing",
      "TypingIsKept",
      (state, event) =>
        event.type === "left"
          ? deliveryStep({ ...state, unsaved: [] }, event)
          : deliveryStep(state, event),
    ],
    [
      "does not leave a join that is answered late",
      "LeavesNothingOpen",
      (state, event) =>
        event.type === "opened" && state.phase.at === "ended"
          ? [state, []]
          : deliveryStep(state, event),
    ],
    [
      "does not ask again",
      "NeverStuck",
      (state, event) => {
        const [next, effects] = deliveryStep(state, event)
        return [next, effects.filter((one) => one.do !== "wait" || one.timer !== "retry")]
      },
    ],
  ]

  it.each(mistakes)(
    "catches one that %s",
    (_, rule, step) => {
      const found = [explore(step, 1, 0), explore(step, 2, 0)].map(
        ({ violation }) => violation?.invariant,
      )
      expect(found).toContain(rule)
    },
    60_000,
  )
})

const live = "live-0"
const bytes = (...values: number[]) => Uint8Array.from(values)
const opened = { writer: 5, canWrite: true, head: 3, state: bytes(1) }

const run = (events: DeliveryEvent[], from = newDelivery) =>
  events.reduce<[Delivery, DeliveryEffect[]]>(
    ([state, all], event) => {
      const [next, effects] = deliveryStep(state, event)
      return [next, [...all, ...effects]]
    },
    [from, []],
  )

const together = (): Delivery =>
  run([
    { type: "linked" },
    { type: "opened", round: 0, liveId: live },
    { type: "joined", round: 0, opened },
  ])[0]

const typed = (...data: number[]): DeliveryEvent => ({
  type: "typed",
  data: bytes(...data),
})
const refused = (why: SaveFailure): DeliveryEvent => ({
  type: "save_failed",
  round: 0,
  why,
})
const told = (effects: DeliveryEffect[]) =>
  effects.flatMap((one) => (one.do === "tell" ? [one.said] : []))
const saves = (effects: DeliveryEffect[]) =>
  effects.flatMap((one) => (one.do === "save" ? [one.updates] : []))
const changed = (seq: number, data: number, more = false): DeliveryEvent => ({
  type: "changed",
  liveId: live,
  seq,
  data: bytes(data),
  more,
})

describe("a document's delivery", () => {
  it("[DOCWIRE-002|test|one-at-a-time] sends one save at a time, with all that waited", () => {
    const [, effects] = run(
      [typed(1), typed(2), typed(3), { type: "saved", round: 0, seq: 4 }],
      together(),
    )
    expect(saves(effects).map(ids)).toEqual([[1], [2, 3]])
  })

  it("[DOCWIRE-002|test|a-large-backlog] sends a large backlog in several saves", () => {
    const data = new Uint8Array(SAVE_BYTES / 2 + 1)
    const large: DeliveryEvent = { type: "typed", data }
    const [away] = run([{ type: "unlinked" }, large, large, large], together())
    const [, effects] = run(
      [
        { type: "linked" },
        { type: "opened", round: 1, liveId: "live-1" },
        { type: "joined", round: 1, opened },
      ],
      away,
    )
    expect(saves(effects).map(({ length }) => length)).toEqual([1])
  })

  it("[DOCWIRE-003|test|the-refused-one-only] saves the changes before one that is refused", () => {
    const [state, effects] = run(
      [
        typed(1),
        typed(2),
        typed(3),
        { type: "saved", round: 0, seq: 4 },
        refused("too_large"),
        { type: "saved", round: 0, seq: 5 },
        refused("too_large"),
      ],
      together(),
    )
    expect(saves(effects).map(ids)).toEqual([[1], [2, 3], [2], [3]])
    expect(told(effects)).toContainEqual({ say: "not_saved", reason: "too_large" })
    expect(state).toMatchObject({ unsaved: [], startOver: "too_large" })
    expect(effects).toContainEqual({ do: "join", round: 1, whole: true })
  })

  it("[DOCWIRE-003|test|read-only] says that the document can only be read", () => {
    const [, effects] = run([typed(1), refused("read_only")], together())
    expect(told(effects).slice(0, 2)).toEqual([
      { say: "access", canWrite: false },
      { say: "not_saved", reason: "read_only" },
    ])
  })

  it("[DOCWIRE-003|test|missing-twice] takes a change that stays refused as missing alone", () => {
    const again: DeliveryEvent[] = [
      { type: "opened", round: 2, liveId: "live-2" },
      { type: "joined", round: 2, opened },
    ]
    const [, effects] = run(
      [
        { type: "unlinked" },
        typed(1),
        typed(2),
        { type: "linked" },
        { type: "opened", round: 1, liveId: "live-1" },
        { type: "joined", round: 1, opened },
        { type: "save_failed", round: 1, why: "missing" },
        ...again,
        { type: "save_failed", round: 2, why: "missing" },
        { type: "saved", round: 2, seq: 4 },
        { type: "save_failed", round: 2, why: "missing" },
      ],
      together(),
    )
    expect(saves(effects).map(ids)).toEqual([[1, 2], [1, 2], [1], [2]])
    expect(told(effects)).not.toContainEqual(
      expect.objectContaining({ say: "not_saved" }),
    )
  })

  it("[DOCWIRE-003|test|typed-while-starting-over] says so when more was typed before it started over", () => {
    const [state, effects] = run([typed(1), refused("too_large"), typed(2)], together())
    const lost = { say: "not_saved", reason: "too_large" }
    expect(told(effects).filter(({ say }) => say === "not_saved")).toEqual([lost])
    const join: DeliveryEvent[] = [
      { type: "opened", round: 1, liveId: "live-1" },
      { type: "joined", round: 1, opened },
    ]
    expect(told(run(join, state)[1])[0]).toEqual(lost)
    expect(told(run([{ type: "left" }], state)[1])).toEqual([])
  })

  it.each(["no_access", "deleted"] as const)(
    "[DOCWIRE-006|test|ends-with-typing] says what is lost when the document ends with %s",
    (reason) => {
      const [, effects] = run(
        [typed(1), { type: "over", liveId: live, reason }],
        together(),
      )
      expect(told(effects)).toEqual([
        { say: "not_saved", reason },
        { say: "ended", reason },
      ])
    },
  )

  it("[DOCWIRE-004|test|still-arriving] waits on while a missing change is arriving in pieces", () => {
    const gap: DeliveryEvent = { type: "timer", timer: "gap", round: 0 }
    const [state] = run(
      [changed(4, 1, true), typed(1), { type: "saved", round: 0, seq: 5 }],
      together(),
    )
    const [waiting, effects] = run([gap], state)
    expect(effects).toEqual([expect.objectContaining({ timer: "gap" })])
    expect(run([changed(4, 2), gap], waiting)[0].phase.at).toBe("together")
  })

  it("[DOCWIRE-005|test|unreadable] waits longer each time something can't be read", () => {
    let state = together()
    let waits = 0
    for (let time = 0; time < 5; time += 1) {
      const [next, effects] = run([{ type: "unsure" }], state)
      waits += effects.filter((one) => one.do === "wait").length
      const { round } = next
      state = run(
        [
          { type: "timer", timer: "retry", round },
          { type: "opened", round, liveId: `live-${round}` },
          { type: "joined", round, opened },
        ],
        next,
      )[0]
    }
    expect(waits).toBe(4)
    const steady: DeliveryEvent = { type: "timer", timer: "steady", round: state.round }
    expect(run([steady, { type: "unsure" }], state)[0].phase.at).toBe("joining")
  })

  it("[DOCWIRE-005|test|unreadable-while-typing] waits longer also when saves go well between", () => {
    let state = together()
    let joins = 0
    for (let time = 0; time < 10; time += 1) {
      const { round } = state
      const [next, effects] = run(
        [typed(1), { type: "saved", round, seq: undefined }, { type: "unsure" }],
        state,
      )
      joins += effects.filter((one) => one.do === "join").length
      const again = next.round
      state = run(
        [
          { type: "timer", timer: "retry", round: again },
          { type: "opened", round: again, liveId: `live-${again}` },
          { type: "joined", round: again, opened },
        ],
        next,
      )[0]
    }
    expect(joins).toBe(1)
  })

  it("[DOCWIRE-006|test|left-while-starting-over] tells what is lost and leaves at once", () => {
    const [state, effects] = run(
      [
        typed(1),
        refused("too_large"),
        typed(2),
        { type: "left" },
        { type: "opened", round: 1, liveId: "live-1" },
        { type: "joined", round: 1, opened },
      ],
      together(),
    )
    expect(state.phase.at).toBe("ended")
    expect(effects.slice(-2)).toEqual([
      { do: "tell", said: { say: "not_saved", reason: "too_large" } },
      { do: "leave", liveId: "live-1" },
    ])
  })

  it("[DOCWIRE-003|test|the-reason-it-was-refused] keeps the reason when the document ends first", () => {
    const [, effects] = run(
      [
        typed(1),
        refused("too_large"),
        typed(2),
        { type: "join_failed", round: 1, why: "no_access" },
      ],
      together(),
    )
    expect(told(effects).slice(-2)).toEqual([
      { say: "not_saved", reason: "too_large" },
      { say: "ended", reason: "no_access" },
    ])
  })

  it("[DOCWIRE-004|test|a-missing-change] joins again when a change stays missing", () => {
    const [state, effects] = run([changed(5, 9)], together())
    expect(effects).toContainEqual(expect.objectContaining({ timer: "gap" }))
    const gap: DeliveryEvent = { type: "timer", timer: "gap", round: 0 }
    expect(run([gap], state)[1]).toContainEqual({ do: "join", round: 1, whole: false })
    expect(run([changed(4, 8), gap], state)[0].phase.at).toBe("together")
  })

  it("[DOCWIRE-004|test|answered-late] waits for its own save before it calls a change missing", () => {
    const gap: DeliveryEvent = { type: "timer", timer: "gap", round: 0 }
    const [state, waited] = run([typed(1), changed(5, 9), gap], together())
    expect(state.phase.at).toBe("together")
    expect(waited.at(-1)).toMatchObject({ do: "wait", timer: "gap" })
    const mine: DeliveryEvent = { type: "saved", round: 0, seq: 4 }
    expect(run([mine, gap], state)[0].phase.at).toBe("together")
    const later: DeliveryEvent = { type: "saved", round: 0, seq: 6 }
    const [still] = run([typed(2), later], state)
    expect(run([gap], still)[1]).toContainEqual({ do: "join", round: 1, whole: false })
  })

  it("[DOCWIRE-004|test|in-pieces] shows a long change once it is whole", () => {
    const pieces = [changed(4, 1, true), changed(4, 2, true), changed(4, 3)]
    const [, effects] = run(pieces, together())
    expect(told(effects)).toEqual([{ say: "changed", update: bytes(1, 2, 3) }])
  })

  it("[DOCWIRE-005|test|waits-longer] waits longer after each failure", () => {
    let state = run([{ type: "linked" }])[0]
    const waits: number[] = []
    for (let failure = 0; failure < 10; failure += 1) {
      const { round } = state
      const [away, effects] = run([{ type: "join_failed", round, why: "later" }], state)
      waits.push(...effects.flatMap((one) => (one.do === "wait" ? [one.ms] : [])))
      const retry: DeliveryEvent = { type: "timer", timer: "retry", round: away.round }
      state = away.phase.at === "away" ? run([retry], away)[0] : away
    }
    expect(waits[0]).toBe(FIRST_WAIT_MS)
    expect(waits.at(-1)).toBe(LONGEST_WAIT_MS)
    expect(waits).toEqual([...waits].sort((one, other) => one - other))
  })

  it("[DOCWIRE-006|test|leaving-while-away] says so when the last typing never got out", () => {
    const linger: DeliveryEvent = { type: "timer", timer: "linger", round: 0 }
    const [state, effects] = run(
      [{ type: "unlinked" }, typed(1), { type: "left" }, linger],
      together(),
    )
    expect(state.phase.at).toBe("ended")
    expect(told(effects).at(-1)).toEqual({ say: "not_saved", reason: "unreachable" })
  })
})
