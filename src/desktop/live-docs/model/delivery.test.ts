import {
  added,
  answered,
  diskStep,
  givenUp,
  handedOut,
  isKept,
  lockedQueue,
  notWritten,
  tookOver,
  unanswered,
  unlocked,
  written,
  type Aside,
  type Batch,
  type Change,
  type Queue,
} from "@nessalabs/nessa-sync-web/model"
import { describe, expect, it } from "vitest"
import { answersTheRunnerBetweenTests } from "../../../test/answers-the-runner"
import { checkReachable, type Invariant } from "../../model/check-reachable"
import {
  deliveryStep,
  FIRST_WAIT_MS,
  LONGEST_WAIT_MS,
  newCourier,
  newDelivery,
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
  | { is: "save"; round: number; live: string; batch: Batch }
  | { is: "answer"; batch: Batch; event: DeliveryEvent }
  | { is: "copy"; state: number[] }
  | { is: "event"; live: string; event: DeliveryEvent }
  | { is: "timer"; timer: Timer; round: number }

interface World {
  desk: Delivery
  log: number[]
  open: string[]
  joins: number
  flying: Flying[]
  view: number[]
  status: "none" | "together" | "away"
  typed: number[]
  queue: Queue
  disk: readonly (Change | Aside)[]
  unwritten: number[]
  opening: "editor" | "to_unlock" | "courier"
  events: DeliveryEvent[]
  others: number
  faults: number
  refusals: number
  kills: number
  gone: boolean
  left: boolean
  ended: boolean
  broken: string
}

const mine = [1, 2]
const theirs = [8, 9]

interface Trouble {
  faults?: number
  refusals?: number
  kills?: number
  diskFails?: boolean
  copy?: boolean
  alone?: boolean
}

const emptyQueue = unlocked(lockedQueue)

const start = ({
  faults = 0,
  refusals = 0,
  kills = 0,
  diskFails = false,
  copy = false,
  alone = false,
}: Trouble): World => ({
  desk: newDelivery,
  log: [7],
  open: [],
  joins: 0,
  flying: copy ? [{ is: "copy", state: [7] }] : [],
  view: [],
  status: "none",
  typed: [],
  queue: diskFails ? notWritten(emptyQueue, "failed") : emptyQueue,
  disk: [],
  unwritten: [],
  opening: "editor",
  events: [],
  others: alone ? 1 : 0,
  faults,
  refusals,
  kills,
  gone: false,
  left: false,
  ended: false,
  broken: "",
})

const ids = (updates: readonly Uint8Array[]) => updates.flatMap((one) => [...one])
const idsOf = (changes: readonly Change[]) => ids(changes.map(({ bytes }) => bytes))
const waiting = (changes: readonly (Change | Aside)[]) =>
  changes.filter((one) => !("reason" in one))

function hear(world: World, said: Said): World {
  if (world.left || world.ended) return { ...world, broken: "told after the end" }
  switch (said.say) {
    case "joined": {
      const { update, startOver } = said.joined
      const kept = startOver ? [] : world.view
      const view = [...new Set([...kept, ...update])]
      return { ...world, view, status: "together" }
    }
    case "status":
      return { ...world, status: said.status }
    case "changed":
      return { ...world, view: [...new Set([...world.view, ...said.update])] }
    case "ended":
      return { ...world, ended: true }
    default:
      return world
  }
}

const hold = (world: World, queue: Queue): World => {
  if (queue === world.queue) return world
  const event: DeliveryEvent = {
    type: "outbox",
    owed: queue.unsent.length > 0,
    kept: isKept(queue),
  }
  return { ...world, queue, events: [...world.events, event] }
}

const putBack = (queue: Queue) =>
  queue.out === undefined ? queue : unanswered(queue, queue.out)

function perform(world: World, effect: DeliveryEffect): World {
  const fly = (flying: Flying) => ({ ...world, flying: [...world.flying, flying] })
  switch (effect.do) {
    case "join":
      return fly({ is: "join", round: effect.round })
    case "send": {
      const { round, liveId: live, one } = effect
      const [queue, batch] = handedOut(world.queue, one ? 0 : 100)
      if (batch === undefined) {
        const event: DeliveryEvent = { type: "nothing_ready", round }
        return { ...world, events: [...world.events, event] }
      }
      const busy = world.flying.some((one) => one.is === "save" && one.live === live)
      const next = hold(fly({ is: "save", round, live, batch }), queue)
      return busy ? { ...next, broken: "two saves at once" } : next
    }
    case "put_back":
      return hold(world, putBack(world.queue))
    case "give_up":
      return hold(world, givenUp(putBack(world.queue), effect.reason))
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

const settle = (step: Stepper) => (world: World) => {
  let now = world
  while (now.events.length > 0) {
    const [event, ...events] = now.events
    const [desk, effects] = step(now.desk, event!)
    now = effects.reduce(perform, { ...now, events, desk })
  }
  return now
}

const at = (step: Stepper) => (world: World, event: DeliveryEvent) =>
  settle(step)({ ...world, events: [...world.events, event] })

function write(world: World): World {
  const step = diskStep(world.queue)
  if (step === undefined) return world
  const next = hold(world, written(world.queue, step))
  if (step.do === "put") return { ...next, disk: [...world.disk, ...step.changes] }
  const cleared = [...step.arrived.map(({ id }) => id), ...step.dropped]
  const disk = world.disk
    .filter(({ id }) => !cleared.includes(id))
    .map((one) => step.refused.find(({ id }) => id === one.id) ?? one)
  return { ...next, disk }
}

function killed(world: World): World {
  const onDisk = idsOf(world.disk)
  return {
    ...world,
    kills: world.kills - 1,
    desk: newCourier,
    open: [],
    flying: [],
    view: [],
    queue: emptyQueue,
    unwritten: world.typed.filter(
      (id) => !onDisk.includes(id) && !world.log.includes(id),
    ),
    opening: "to_unlock",
    left: true,
    ended: false,
  }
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

const canWrite = ({ queue }: World) =>
  queue.trouble === undefined && diskStep(queue) !== undefined

function actions(world: World): string[] {
  if (world.broken) return []
  const next: string[] = []
  if (!world.left && !world.ended && world.view.length > 0 && world.typed.length < 2)
    next.push("type")
  if (!world.left && !world.ended) next.push("leave")
  if (canWrite(world)) next.push("write")
  if (world.kills > 0) next.push("kill")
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
      if (one.batch.changes.length > 1) next.push(`${index} apart`)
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
        const change = { id: `${id}`, bytes: Uint8Array.of(id) }
        return settle(step)(hold(typed, added(world.queue, change)))
      }
      case "write":
        return settle(step)(write(world))
      case "kill":
        return killed(world)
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
      case "copy": {
        const remembered = {
          writer: 100,
          canWrite: true,
          state: Uint8Array.from(one.state),
        }
        return on(rest, { type: "remembered", remembered })
      }
      case "join": {
        if (world.opening === "to_unlock") {
          const queue = tookOver(emptyQueue, world.disk)
          const unlocked = settle(step)(hold({ ...rest, opening: "courier" }, queue))
          const goesOn = unlocked.desk.phase.at === "joining"
          return goesOn ? { ...unlocked, flying: [...unlocked.flying, one] } : unlocked
        }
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
        const { round, live, batch } = one
        const { length: count } = batch.changes
        const fails = (why: SaveFailure): Flying => ({
          is: "answer",
          batch,
          event: { type: "save_failed", round, count, why },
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
        const fresh = idsOf(batch.changes).filter((id) => !world.log.includes(id))
        const log = [...world.log, ...fresh]
        const seq = fresh.length > 0 ? world.log.length + 1 : undefined
        const landed = { ...rest, log: seq === undefined ? world.log : log }
        if (outcome === "unanswered") {
          return answer({ ...landed, faults: world.faults - 1 }, fails("again"))
        }
        return answer(landed, {
          is: "answer",
          batch,
          event: { type: "saved", round, count, seq },
        })
      }
      case "answer": {
        const { batch, event } = one
        const isSaved = event.type === "saved"
        const queue = isSaved ? answered(world.queue, batch) : world.queue
        return on(hold(rest, queue), event)
      }
      case "event":
        return on(rest, one.event)
      case "timer":
        return on(rest, { type: "timer", timer: one.timer, round: one.round })
    }
  }

const isWaiting = ({ desk, queue }: World) =>
  desk.phase.at === "together" && !desk.phase.sending && queue.unsent.length > 0

const invariants: Invariant<World>[] = [
  {
    name: "TypingIsKept",
    check: ({ queue, disk, log, typed, unwritten }) => {
      const held = [...log, ...unwritten, ...idsOf([...queue.unsent, ...queue.aside])]
      return typed.every((id) => held.includes(id) || idsOf(disk).includes(id))
    },
  },
  {
    name: "SavedInOrder",
    check: ({ log, queue, disk }) => {
      const refused = [...queue.aside, ...disk.filter((one) => "reason" in one)]
      return !log.includes(2) || log.includes(1) || idsOf(refused).includes(1)
    },
  },
  {
    name: "EndsWithNothingOwed",
    check: ({ desk, queue, opening, disk }) => {
      if (desk.phase.at !== "ended") return true
      return (opening === "to_unlock" ? waiting(disk) : queue.unsent).length === 0
    },
  },
  {
    name: "SaysWhetherItIsConnected",
    check: ({ status, desk, left, ended }) =>
      status === "none" ||
      left ||
      ended ||
      (status === "together") === (desk.phase.at === "together"),
  },
  { name: "NothingBroken", check: ({ broken }) => broken === "" },
  {
    name: "EndsTheSame",
    check: (world) => {
      const { desk, flying, log, view, queue } = world
      const isQuiet = flying.every((one) => one.is === "timer" && one.timer !== "gap")
      const still = isQuiet && !canWrite(world)
      if (world.left || desk.phase.at !== "together" || !still) return true
      return (
        queue.unsent.length === 0 && [...view].sort().join() === [...log].sort().join()
      )
    },
  },
  {
    name: "LeavesOnceSaved",
    check: ({ left, desk }) =>
      !left || desk.phase.at !== "together" || desk.owed || desk.phase.sending,
  },
  {
    name: "NeverStuck",
    check: (world) => {
      const { desk, flying } = world
      const { at } = desk.phase
      if (isWaiting(world)) return canWrite(world)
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

const key = ({ desk, ...world }: World) => {
  const out = world.queue.out?.number
  return JSON.stringify([world, desk], (name, value: unknown) => {
    if (name === "batches") return undefined
    if (name === "number") return value === out
    if (name === "tries") return Math.min(value as number, 1)
    return value instanceof Uint8Array || value instanceof Map ? [...value] : value
  })
}

const explore = (step: Stepper, trouble: Trouble) =>
  checkReachable({
    initial: start(trouble),
    actions,
    step: stepWorld(step),
    key,
    invariants,
    maxStates: 400_000,
  })

answersTheRunnerBetweenTests()

describe("[DOCWIRE-001|test|every-order] [DOCAWAY-001|test|every-order] a document's delivery in every order", () => {
  it.each([
    ["one fault", { faults: 1 }],
    ["one refusal", { refusals: 1 }],
    ["a fault and a refusal", { faults: 1, refusals: 1, alone: true }],
    ["two refusals", { refusals: 2 }],
    ["the app killed", { kills: 1 }],
    ["the app killed twice", { kills: 2 }],
    ["a fault and the app killed", { faults: 1, kills: 1 }],
    ["a refusal and the app killed", { refusals: 1, kills: 1 }],
    ["a copy", { copy: true }],
    ["a copy and a fault", { copy: true, faults: 1, alone: true }],
    ["a copy and a refusal", { copy: true, refusals: 1, alone: true }],
    ["a copy and the app killed", { copy: true, kills: 1, alone: true }],
    ["a disk that fails, and a fault", { diskFails: true, faults: 1 }],
    ["a disk that fails, and a refusal", { diskFails: true, refusals: 1 }],
  ] satisfies [string, Trouble][])(
    "keeps every rule with %s",
    (_, trouble) => {
      const result = explore(deliveryStep, trouble)
      expect(result.violation?.path).toBeUndefined()
      expect(result.truncated).toBe(false)
      expect(result.visited).toBeGreaterThan(100)
    },
    60_000,
  )

  const mistakes: [string, string, Stepper][] = [
    [
      "does not put back what was on its way when the document is joined again",
      "EndsTheSame",
      (state, event) => {
        const [next, effects] = deliveryStep(state, event)
        return [next, effects.filter((one) => one.do !== "put_back")]
      },
    ],
    [
      "ends without giving up what can't be saved",
      "EndsWithNothingOwed",
      (state, event) => {
        const [next, effects] = deliveryStep(state, event)
        return [next, effects.filter((one) => one.do !== "give_up")]
      },
    ],
    [
      "never says that nothing was ready",
      "EndsTheSame",
      (state, event) =>
        event.type === "nothing_ready" ? [state, []] : deliveryStep(state, event),
    ],
    [
      "ends before it knows what an earlier window left",
      "EndsWithNothingOwed",
      (state, event) =>
        event.type === "linked" && state.leaving
          ? deliveryStep({ ...state, owed: false }, { type: "left" })
          : deliveryStep(state, event),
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
      "EndsWithNothingOwed",
      (state, event) =>
        event.type === "left"
          ? deliveryStep({ ...state, owed: false }, event)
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
      "shows a copy that was read late",
      "SaysWhetherItIsConnected",
      (state, event) =>
        event.type === "remembered"
          ? deliveryStep({ ...state, shown: false }, event)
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
      const troubles = [{ copy: true }, { kills: 1 }, { faults: 1 }, { faults: 2 }]
      const isCaught = troubles.some(
        (trouble) => explore(step, trouble).violation?.invariant === rule,
      )
      expect(isCaught).toBe(true)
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

const owed: DeliveryEvent = { type: "outbox", owed: true, kept: true }
const notKept: DeliveryEvent = { ...owed, kept: false }
const nothing: DeliveryEvent = { ...owed, owed: false }
const answer = (round: number, seq?: number, count = 1): DeliveryEvent => ({
  type: "saved",
  round,
  count,
  seq,
})
const refused = (why: SaveFailure, count = 1, round = 0): DeliveryEvent => ({
  type: "save_failed",
  round,
  count,
  why,
})
const told = (effects: DeliveryEffect[]) =>
  effects.flatMap((one) => (one.do === "tell" ? [one.said] : []))
const givenUpFor = (effects: DeliveryEffect[]) =>
  effects.flatMap((one) => (one.do === "give_up" ? [one.reason] : []))
const sends = (effects: DeliveryEffect[]) =>
  effects.flatMap((one) => (one.do === "send" ? [one.one ? "one" : "all"] : []))
const changed = (seq: number, data: number, more = false): DeliveryEvent => ({
  type: "changed",
  liveId: live,
  seq,
  data: bytes(data),
  more,
})

describe("a document's delivery", () => {
  it("[DOCWIRE-002|test|one-at-a-time] sends again only once the save before is answered", () => {
    const [state, first] = run([owed, owed, owed], together())
    expect(sends(first)).toEqual(["all"])
    expect(sends(run([answer(0, 4)], state)[1])).toEqual(["all"])
    expect(sends(run([nothing, answer(0, 4)], state)[1])).toEqual([])
  })

  it("[DOCWIRE-002|test|not-on-disk-yet] waits for the disk when nothing may go out yet", () => {
    const [state, effects] = run(
      [notKept, { type: "nothing_ready", round: 0 }],
      together(),
    )
    expect(sends(effects)).toEqual(["all"])
    expect(sends(run([owed], state)[1])).toEqual(["all"])
  })

  it("[DOCWIRE-003|test|the-refused-one-only] saves the changes before one that is refused", () => {
    const [state, effects] = run(
      [owed, refused("too_large", 2), answer(0, 5), refused("too_large"), nothing],
      together(),
    )
    expect(sends(effects)).toEqual(["all", "one", "one"])
    expect(givenUpFor(effects)).toEqual(["too_large"])
    expect(state).toMatchObject({ owed: false, startOver: "too_large" })
    expect(effects).toContainEqual({ do: "join", round: 1, whole: true })
  })

  it("[DOCWIRE-003|test|read-only] says that the document can only be read", () => {
    const [, effects] = run([owed, refused("read_only")], together())
    expect(told(effects)[0]).toEqual({ say: "access", canWrite: false })
    expect(givenUpFor(effects)).toEqual(["read_only"])
  })

  it("[DOCWIRE-003|test|missing-twice] takes a change that stays refused as missing alone", () => {
    const again: DeliveryEvent[] = [
      { type: "opened", round: 1, liveId: "live-1" },
      { type: "joined", round: 1, opened },
    ]
    const [, effects] = run(
      [
        owed,
        refused("missing", 2),
        ...again,
        refused("missing", 2, 1),
        answer(1, 4),
        refused("missing", 1, 1),
      ],
      together(),
    )
    expect(sends(effects)).toEqual(["all", "all", "one", "one"])
    expect(givenUpFor(effects)).toEqual([])
  })

  it("[DOCWIRE-003|test|typed-while-starting-over] gives up also what was typed before it started over", () => {
    const [state, effects] = run([owed, refused("too_large"), nothing, owed], together())
    expect(givenUpFor(effects)).toEqual(["too_large"])
    const join: DeliveryEvent[] = [
      { type: "opened", round: 1, liveId: "live-1" },
      { type: "joined", round: 1, opened },
    ]
    expect(givenUpFor(run(join, state)[1])).toEqual(["too_large"])
    expect(givenUpFor(run([{ type: "left" }], state)[1])).toEqual([])
  })

  it.each(["no_access", "deleted"] as const)(
    "[DOCWIRE-006|test|ends-with-typing] gives up what is unsaved when the document ends with %s",
    (reason) => {
      const [, effects] = run([owed, { type: "over", liveId: live, reason }], together())
      expect(givenUpFor(effects)).toEqual([reason])
      expect(told(effects)).toEqual([{ say: "ended", reason }])
    },
  )

  it("[DOCWIRE-004|test|still-arriving] waits on while a missing change is arriving in pieces", () => {
    const gap: DeliveryEvent = { type: "timer", timer: "gap", round: 0 }
    const [state] = run([changed(4, 1, true), owed, answer(0, 5)], together())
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
      const [next, effects] = run([owed, answer(round), { type: "unsure" }], state)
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
        owed,
        refused("too_large"),
        nothing,
        owed,
        { type: "left" },
        { type: "opened", round: 1, liveId: "live-1" },
        { type: "joined", round: 1, opened },
      ],
      together(),
    )
    expect(state.phase.at).toBe("ended")
    expect(effects.slice(-2)).toEqual([
      { do: "give_up", reason: "too_large" },
      { do: "leave", liveId: "live-1" },
    ])
  })

  it("[DOCWIRE-003|test|the-reason-it-was-refused] keeps the reason when the document ends first", () => {
    const [, effects] = run(
      [
        owed,
        refused("too_large"),
        nothing,
        owed,
        { type: "join_failed", round: 1, why: "no_access" },
      ],
      together(),
    )
    expect(givenUpFor(effects)).toEqual(["too_large", "too_large"])
    expect(told(effects).at(-1)).toEqual({ say: "ended", reason: "no_access" })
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
    const [state, waited] = run([owed, changed(5, 9), gap], together())
    expect(state.phase.at).toBe("together")
    expect(waited.at(-1)).toMatchObject({ do: "wait", timer: "gap" })
    const mine: DeliveryEvent = answer(0, 4)
    expect(run([mine, gap], state)[0].phase.at).toBe("together")
    const later: DeliveryEvent = answer(0, 6)
    const [still] = run([owed, later], state)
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

  const linger: DeliveryEvent = { type: "timer", timer: "linger", round: 0 }

  it("[DOCWIRE-006|test|leaving-while-away] gives up what could be neither saved nor kept", () => {
    const [state, effects] = run(
      [{ type: "unlinked" }, notKept, { type: "left" }, linger],
      together(),
    )
    expect(state.phase.at).toBe("ended")
    expect(givenUpFor(effects)).toEqual(["unreachable"])
  })

  it("[DOCWIRE-009|test|left-while-away] goes on until what is kept on disk is saved", () => {
    const [state, effects] = run(
      [{ type: "unlinked" }, owed, { type: "left" }, linger],
      together(),
    )
    expect(effects.at(-1)).toMatchObject({ do: "wait", timer: "linger" })
    const [saved, later] = run(
      [
        { type: "linked" },
        { type: "opened", round: 1, liveId: "live-1" },
        { type: "joined", round: 1, opened },
        nothing,
        answer(1, 4),
      ],
      state,
    )
    expect(sends(later)).toEqual(["all"])
    expect(saved.phase.at).toBe("ended")
    expect(givenUpFor(later)).toEqual([])
  })

  it.each([true, false])(
    "[DOCWIRE-009|test|can-not-be-opened-now] gives up only what isn't on disk when a document can't be opened (kept: %s)",
    (kept) => {
      const failed: DeliveryEvent = { type: "join_failed", round: 1, why: "failed" }
      const [, effects] = run([{ ...owed, kept }, { type: "unsure" }, failed], together())
      expect(givenUpFor(effects)).toEqual(kept ? [] : ["failed"])
    },
  )
})
