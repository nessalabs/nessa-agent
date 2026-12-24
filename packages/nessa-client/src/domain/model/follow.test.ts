import { describe, expect, it } from "vitest"
import {
  checkReachable,
  reachableStates,
} from "../../../../../src/desktop/model/check-reachable"
import {
  canOpen,
  canTake,
  connected,
  ended,
  gone,
  FOLLOW_ROOM,
  left,
  lost,
  newFollow,
  opened,
  opensAfter,
  received,
  rested,
  stateOf,
  steady,
  take,
  thrown,
  unanswered,
  type Follow,
  type Part,
} from "./follow"
import { pauseMs } from "./follow-pause"

type Row = readonly [row: number, change: number]
type Rows = readonly number[]

interface Gateway {
  readonly placesInAStart: boolean
  readonly endsEmpty: boolean
}

interface Place {
  readonly scope: number
  readonly bound: number
  readonly last: number
  readonly starting: boolean
}

interface World {
  readonly rows: Rows
  readonly scope: number
  readonly faults: number
  readonly allowed: boolean
  readonly served: { readonly place: Place; readonly answered: boolean } | undefined
  readonly wire: Part<Row> | "again" | "refused" | undefined
  readonly follow: Follow<Row, "refused">
  readonly shown: Rows
  readonly heard: boolean
  readonly missed: boolean
  readonly complete: boolean
  readonly threw: boolean
  readonly broke: string | undefined
}

const WORKS = [
  "connect",
  "open",
  "send",
  "refuse",
  "rest",
  "receive",
  "take",
  "throw",
] as const
const HAPPENS = ["write 0", "write 1", "replace", "revoke", "lose", "let go"] as const
const ACTIONS = [...WORKS, ...HAPPENS]
type Action = (typeof ACTIONS)[number]
type Step = (world: World, action: Action) => World | undefined

const NOWHERE: Place = { scope: 0, bound: 0, last: 0, starting: false }
const MAX_CHANGE = 3
const headOf = (rows: Rows) => Math.max(...rows)
const read = (place: string | undefined): Place =>
  place === undefined ? NOWHERE : (JSON.parse(place) as Place)

const initial = (room: number, faults: number): World => ({
  rows: [1, 2],
  scope: 1,
  faults,
  allowed: true,
  served: undefined,
  wire: undefined,
  follow: newFollow({ connected: true, room }),
  shown: [0, 0],
  heard: false,
  missed: true,
  complete: false,
  threw: false,
  broke: undefined,
})

const changesWhere = (rows: Rows, holds: (change: number) => boolean): Row[] =>
  rows
    .flatMap((change, row): Row[] => (holds(change) ? [[row, change]] : []))
    .sort((a, b) => a[1] - b[1])
const toWalk = (rows: Rows, at: Place) =>
  changesWhere(rows, (change) => change < at.last && change <= at.bound)
const madeLater = (rows: Rows, at: Place) =>
  changesWhere(rows, (change) => change > at.bound)

function tell(
  { rows, scope, served }: World,
  gateway: Gateway,
): { readonly part: Part<Row>; readonly place: Place } | undefined {
  if (!served) return undefined
  const whole = served.place.scope !== scope
  const from = whole
    ? { scope, bound: headOf(rows), last: headOf(rows) + 1, starting: true }
    : served.place
  const newest = toWalk(rows, from).at(-1)
  const oldest = madeLater(rows, from)[0]
  const change = newest ?? oldest
  if (!change && !from.starting) {
    return served.answered ? undefined : { place: from, part: {} }
  }
  const next = newest
    ? { ...from, last: newest[1] }
    : { ...from, last: 0, bound: oldest?.[1] ?? from.bound }
  const isLeft = toWalk(rows, next).length + madeLater(rows, next).length > 0
  const more = isLeft || (gateway.endsEmpty && from.starting && change !== undefined)
  const place = { ...next, starting: from.starting && more }
  const saysPlace = gateway.placesInAStart || !place.starting
  return {
    place,
    part: {
      ...(change ? { change } : {}),
      ...(whole ? { whole } : {}),
      ...(more ? { more } : {}),
      ...(saysPlace ? { place: JSON.stringify(place) } : {}),
    },
  }
}

function happens(world: World, action: Action): World | undefined {
  const { follow, faults, rows } = world
  if (action === "write 0" || action === "write 1") {
    const row = action === "write 0" ? 0 : 1
    const change = headOf(rows) + 1
    if (change > MAX_CHANGE) return undefined
    return { ...world, rows: rows.map((at, i) => (i === row ? change : at)) }
  }
  if (faults === 0) return undefined
  const fault = { ...world, faults: faults - 1 }
  if (action === "replace") return { ...fault, scope: world.scope + 1, rows: [2, 1] }
  if (action === "revoke") return world.allowed ? { ...fault, allowed: false } : undefined
  if (action === "lose") {
    return follow.connected
      ? { ...fault, served: undefined, wire: undefined, follow: lost(follow) }
      : undefined
  }
  return world.served && !world.wire
    ? { ...fault, wire: "again", served: undefined }
    : undefined
}

function works(world: World, action: Action, gateway: Gateway): World | undefined {
  const { follow, served, wire } = world
  switch (action) {
    case "connect":
      return follow.connected ? undefined : { ...world, follow: connected(follow) }
    case "open": {
      const next = opened(follow)
      const place = read(opensAfter(follow))
      return (
        next && {
          ...world,
          follow: next,
          wire: undefined,
          heard: false,
          missed: true,
          served: { place, answered: false },
        }
      )
    }
    case "send": {
      if (wire || !world.allowed) return undefined
      const told = tell(world, gateway)
      return (
        told && {
          ...world,
          wire: told.part,
          served: { place: told.place, answered: true },
        }
      )
    }
    case "refuse":
      return served && !wire && !world.allowed
        ? { ...world, wire: "refused", served: undefined }
        : undefined
    case "rest":
      return follow.phase.at === "between" && follow.phase.resting
        ? { ...world, follow: rested(follow) }
        : undefined
    case "receive":
      return wire ? receive({ ...world, wire: undefined }, wire) : undefined
    case "take": {
      const next = take(follow)
      if (!next) return undefined
      const shown = next.taken.start ? [0, 0] : [...world.shown]
      for (const [row, change] of next.taken.changes) shown[row] = change
      return {
        ...world,
        follow: next.follow,
        shown,
        complete: !next.follow.starting,
        missed: world.missed && !world.heard,
      }
    }
    case "throw": {
      const next = thrown(follow)
      return next && { ...world, follow: next.follow, threw: true }
    }
    default:
      return happens(world, action)
  }
}

function receive(world: World, wire: NonNullable<World["wire"]>): World {
  const { follow } = world
  if (wire === "again") {
    return { ...world, follow: ended(follow, follow.open, { again: true }) }
  }
  if (wire === "refused") {
    const ending = { again: false, refusal: wire } as const
    return { ...world, follow: ended(follow, follow.open, ending) }
  }
  const next = received(follow, follow.open, wire)
  const { waiting } = next.follow
  const nothingNew = !waiting || (!waiting.start && !waiting.last)
  return {
    ...world,
    heard: world.heard || !wire.more,
    missed: world.missed && (wire.more === true || !nothingNew),
    complete: world.complete || (!wire.more && nothingNew),
    follow: next.follow,
    ...(next.stop ? { served: undefined } : {}),
  }
}

function breaks(before: World, after: World, action: Action): string | undefined {
  if (action === "open" && !before.follow.connected) return "opened offline"
  const isRefused = (world: World) => world.follow.phase.at === "refused" || world.threw
  if (isRefused(before) && !isRefused(after)) return "forgot a refusal"
  const vanished = canTake(before.follow) && after.follow.waiting === undefined
  if (vanished && action !== "take") return "dropped what waited"
  return undefined
}

const stepWith =
  (gateway: Gateway): Step =>
  (world, action) => {
    if (world.follow.phase.at === "over") return undefined
    const next = works(world, action, gateway)
    return next && { ...next, broke: breaks(world, next, action) }
  }

const invariantsFor = (step: Step) => [
  {
    name: "ends up to date",
    check: (world: World) =>
      world.threw ||
      WORKS.some((action) => step(world, action) !== undefined) ||
      (JSON.stringify(world.shown) === JSON.stringify(world.rows) &&
        !world.follow.halfway),
  },
  {
    name: "never opens offline, forgets a refusal or drops what waits",
    check: (world: World) => world.broke === undefined,
  },
  {
    name: "waits for no more than its room",
    check: (world: World) => (world.follow.waiting?.used ?? 0) <= world.follow.room,
  },
  {
    name: "throws only what the gateway refused",
    check: (world: World) => !world.threw || !world.allowed,
  },
  {
    name: "says live only for a complete and current copy",
    check: (world: World) =>
      stateOf(world.follow)?.state !== "live" ||
      (!world.missed && world.complete && !world.follow.waiting?.start),
  },
  {
    name: "gives a later start in one piece",
    check: (world: World) => !world.follow.shownWhole || world.complete,
  },
]

const explored = (gateway: Gateway, room: number) => ({
  initial: initial(room, 2),
  actions: ACTIONS,
  step: stepWith(gateway),
  key: (world: World) =>
    JSON.stringify({ ...world, follow: { ...world.follow, open: 0, tries: 0 } }),
  maxStates: 400_000,
})

describe("every state a follow can reach", () => {
  const places = { placesInAStart: true, endsEmpty: false }
  for (const [name, gateway, room] of [
    ["[FOLLOW-007|test|every-state-with-places] with a place in every part", places, 1],
    ["[FOLLOW-007|test|every-state-with-room-for-two] with room for two", places, 2],
    [
      "[FOLLOW-007|test|every-state-with-late-places] with a place only at the end of a start",
      { placesInAStart: false, endsEmpty: false },
      1,
    ],
    [
      "[FOLLOW-007|test|every-state-with-empty-ends] with an empty last part of a start",
      { placesInAStart: true, endsEmpty: true },
      1,
    ],
  ] as const) {
    it(name, () => {
      const spec = explored(gateway, room)
      const result = checkReachable({ ...spec, invariants: invariantsFor(spec.step) })
      expect(result.violation).toBeUndefined()
      expect(result.truncated).toBe(false)
    })
  }

  it("reaches a refusal, a live follow and a start that is held back", () => {
    const { states } = reachableStates(explored(places, 1))
    const reaches = (holds: (world: World) => boolean) =>
      states.some(({ state }) => holds(state))
    expect(reaches((world) => world.threw)).toBe(true)
    expect(reaches((world) => stateOf(world.follow)?.state === "live")).toBe(true)
    expect(
      reaches(({ follow }) => follow.waiting !== undefined && !canTake(follow)),
    ).toBe(true)
  })
})

type Numbers = Follow<number, string>

function open(follow: Numbers): Numbers {
  const next = opened(follow)
  if (!next) throw new Error("The follow cannot open")
  return next
}

const following = (after?: string): Numbers =>
  open(newFollow({ connected: true, ...(after ? { after } : {}) }))

const receiving = (follow: Numbers, ...parts: readonly Part<number>[]): Numbers =>
  parts.reduce((at, part) => received(at, at.open, part).follow, follow)

const taking = (follow: Numbers): Numbers => {
  const next = take(follow)
  if (!next) throw new Error("Nothing can be taken")
  return next.follow
}

function keptBeforeStop(follow: Numbers, part: (change: number) => Part<number>): number {
  for (let kept = 0; kept < 100; kept += 1) {
    const next = received(follow, follow.open, part(kept))
    if (next.stop) return kept
    follow = next.follow
  }
  return Number.POSITIVE_INFINITY
}

const placed = (change: number): Part<number> => ({ change, place: `${change}` })
const placeless = (change: number): Part<number> => ({ change })
const wholeOf = (change: number): Part<number> => ({ ...placed(change), whole: true })

describe("room", () => {
  it("[FOLLOW-007|test|slow-caller] keeps sixteen changes, then opens after them", () => {
    expect(keptBeforeStop(following("a"), placed)).toBe(FOLLOW_ROOM)
    const parts = Array.from({ length: FOLLOW_ROOM + 1 }, (_, i) => placed(i + 1))
    const full = receiving(following("a"), ...parts)
    expect(canOpen(full)).toBe(false)
    expect(full.tries).toBe(0)
    expect(take(full)?.taken.changes).toHaveLength(FOLLOW_ROOM)
    expect(canOpen(taking(full))).toBe(true)
    expect(opensAfter(taking(full))).toBe("16")
  })

  it("counts a start once, however long", () => {
    const parts = Array.from({ length: 100 }, (_, i) => ({ change: i, more: true }))
    const long = receiving(following(), { change: 0, whole: true, more: true }, ...parts)
    expect(take(long)?.taken.changes).toHaveLength(101)
    const complete = receiving(following(), wholeOf(0))
    expect(keptBeforeStop(complete, placed)).toBe(FOLLOW_ROOM - 1)
  })

  it("counts the facts told at an open once, and later ones each", () => {
    const facts = Array.from({ length: 40 }, (_, i) => ({ change: i, more: true }))
    const told = receiving(following("a"), ...facts, {})
    expect(take(told)?.taken.changes).toHaveLength(40)
    expect(keptBeforeStop(told, placeless)).toBe(FOLLOW_ROOM - 1)
  })
})

describe("places", () => {
  it("drops what belongs to an earlier open", () => {
    const again = open(connected(lost(following("a"))))
    expect(received(again, 1, placed(1)).follow).toBe(again)
    expect(ended(again, 1, { again: false, refusal: "no" })).toBe(again)
    expect(unanswered(again, 1)).toEqual({ follow: again, stop: false })
  })

  it("[FOLLOW-007|test|cut-start] goes on inside a later start that was cut", () => {
    const cut = connected(lost(receiving(following("a"), { ...wholeOf(1), more: true })))
    expect(opensAfter(cut)).toBe("1")
    const whole = receiving(open(cut), placed(2))
    expect(take(whole)?.taken).toEqual({
      start: true,
      changes: [1, 2],
      more: false,
      place: "2",
    })
  })

  it("asks for a new start when a cut start has no place", () => {
    const cut = lost(receiving(following("a"), { change: 1, whole: true, more: true }))
    expect(opensAfter(cut)).toBeUndefined()
  })

  it("keeps the place of a part without a change", () => {
    expect(opensAfter(receiving(following("a"), { place: "b" }))).toBe("b")
    expect(opensAfter(receiving(following("a"), {}))).toBe("a")
  })

  it("shows the first start as it comes and a later one whole", () => {
    const part = { ...wholeOf(1), more: true }
    expect(take(receiving(following(), part))?.taken).toEqual({
      start: true,
      changes: [1],
      more: true,
      place: "1",
    })
    const later = receiving(following("a"), part)
    expect(take(later)).toBeUndefined()
    expect(take(receiving(later, placed(2)))?.taken).toEqual({
      start: true,
      changes: [1, 2],
      more: false,
      place: "2",
    })
  })
})

describe("[FOLLOW-007|test|says-more] what one read tells", () => {
  const step = (follow: Numbers) => take(follow)?.taken

  it("says with each step whether more of the same read is coming", () => {
    const half = receiving(following("a"), { ...placed(1), more: true })
    expect(step(half)).toEqual({ start: false, changes: [1], more: true, place: "1" })
    const rest = receiving(taking(half), placed(2))
    expect(step(rest)).toEqual({ start: false, changes: [2], more: false, place: "2" })
    expect(step(receiving(half, placed(2)))).toEqual({
      start: false,
      changes: [1, 2],
      more: false,
      place: "2",
    })
  })

  it("tells the end also when the last part changes nothing, and after a cut", () => {
    const half = taking(receiving(following("a"), { ...placed(1), more: true }))
    const end = { start: false, changes: [], more: false }
    expect(step(receiving(half, { place: "2" }))).toEqual({ ...end, place: "2" })
    const again = open(connected(lost(half)))
    expect(step(receiving(again, {}))).toEqual({ ...end, place: "1" })
    expect(step(receiving(taking(receiving(again, {})), {}))).toBeUndefined()
  })
})

describe("a connection that is gone for good", () => {
  it("gives what waits, then throws why, once", () => {
    const waiting = receiving(following(), wholeOf(1))
    const over = gone(waiting, "signed_out")
    expect(thrown(over)).toBeUndefined()
    const empty = taking(over)
    expect(thrown(empty)?.refusal).toBe("signed_out")
    expect(thrown(gone(gone(empty, "later"), "later"))?.refusal).toBe("signed_out")
    const left = thrown(empty)?.follow
    expect(left && gone(left, "later")).toBe(left)
  })
})

describe("the state it tells", () => {
  const told = (follow: Numbers) => stateOf(follow)?.state

  it("is opening until the caller took all of a first start", () => {
    const first = taking(receiving(following(), { ...wholeOf(1), more: true }))
    const last = receiving(first, placed(2))
    expect(told(last)).toBe("opening")
    expect(told(taking(last))).toBe("live")
    const empty = receiving(first, { place: "2" })
    expect(told(empty)).toBe("live")
    expect(told(taking(empty))).toBe("live")
  })

  it("replaces what waits with a later start", () => {
    const changed = receiving(following("a"), placed(1), placed(2))
    expect(take(receiving(changed, wholeOf(3)))?.taken).toEqual({
      start: true,
      changes: [3],
      more: false,
      place: "3",
    })
  })

  it("gives a long later start in order", () => {
    const numbers = Array.from({ length: 50_000 }, (_, index) => index)
    let follow = receiving(following("a"), { whole: true, more: true })
    for (const change of numbers) follow = receiving(follow, { change, more: true })
    const last = receiving(follow, { place: "b" })
    expect(take(last)?.taken).toEqual({
      start: true,
      changes: numbers,
      more: false,
      place: "b",
    })
  })

  it("holds back a later start after a first start that ended empty", () => {
    const first = taking(receiving(following(), { ...wholeOf(1), more: true }))
    const later = receiving(first, { place: "2" }, { ...wholeOf(3), more: true })
    expect(canTake(later)).toBe(false)
    expect(told(later)).toBe("catching up")
  })

  it("is catching up until the caller took a later start", () => {
    const start = receiving(following("a"), wholeOf(1))
    expect(told(start)).toBe("catching up")
    expect(told(taking(start))).toBe("live")
  })

  it("is live once the gateway had no more to say, and stays so in a burst", () => {
    const burst = { ...placed(1), more: true }
    expect(told(following("a"))).toBe("catching up")
    expect(told(receiving(following("a"), burst))).toBe("catching up")
    expect(told(receiving(following("a"), {}))).toBe("live")
    expect(told(receiving(following("a"), {}, burst))).toBe("live")
    expect(told(taking(receiving(following("a"), {}, burst)))).toBe("live")
  })

  it("is catching up until the caller took what it had missed", () => {
    const missed = receiving(following("a"), { ...placed(1), more: true }, placed(2))
    expect(told(missed)).toBe("catching up")
    expect(told(taking(missed))).toBe("live")
  })

  it("stays live when a newer picture waits, and leaves live for a replaced log", () => {
    const picture = { change: 1, whole: true }
    const shown = taking(receiving(following(), picture))
    const newer = receiving(shown, { change: 2, whole: true })
    expect(told(newer)).toBe("live")
    expect(take(newer)?.taken).toEqual({ start: true, changes: [2], more: false })
    expect(told(receiving(shown, wholeOf(2)))).toBe("catching up")
    expect(told(receiving(shown, { ...picture, more: true }))).toBe("catching up")
  })

  it("is waiting while offline, without the code of an earlier ending", () => {
    const resting = ended(following("a"), 1, { again: true, code: "busy" })
    expect(stateOf(resting)).toEqual({ state: "waiting", code: "busy" })
    expect(stateOf(lost(resting))).toEqual({ state: "waiting" })
    expect(opened(connected(lost(resting)))).toBeUndefined()
    expect(opened(rested(lost(resting)))).toBeUndefined()
  })
})

describe("endings", () => {
  it("[FOLLOW-007|test|longer-waits] waits longer each time and starts over once live", () => {
    let follow = following("a")
    const pauses: number[] = []
    for (let i = 1; i <= 8; i += 1) {
      follow = ended(follow, i, { again: true })
      expect(canOpen(follow)).toBe(false)
      pauses.push(pauseMs(follow, 1))
      follow = open(rested(follow))
    }
    expect(pauses).toEqual([250, 500, 1000, 2000, 4000, 8000, 10_000, 10_000])
    expect(steady(follow, 9).tries).toBe(8)
    const live = receiving(follow, {})
    expect(steady(live, 8).tries).toBe(8)
    const calm = ended(steady(live, 9), 9, { again: true })
    expect([pauseMs(calm, 0), pauseMs(calm, 1)]).toEqual([125, 250])
  })

  it("lets the caller take what waits before it throws", () => {
    const waiting = receiving(following("a"), placed(1))
    const refused = lost(ended(waiting, 1, { again: false, refusal: "gone" }))
    expect(stateOf(refused)).toBeUndefined()
    expect(thrown(refused)).toBeUndefined()
    expect(take(refused)?.taken.changes).toEqual([1])
    expect(thrown(taking(refused))?.refusal).toBe("gone")
  })

  it("stops an open that was never answered, once", () => {
    const given = unanswered(following("a"), 1)
    expect(given.stop).toBe(true)
    expect(stateOf(given.follow)).toEqual({ state: "waiting" })
    expect(unanswered(given.follow, 1).stop).toBe(false)
  })

  it("stops on the gateway only while the gateway follows", () => {
    expect(left(following()).stop).toBe(true)
    expect(left(lost(following())).stop).toBe(false)
    expect(left(newFollow({ connected: true })).stop).toBe(false)
    expect(take(left(receiving(following(), placed(1))).follow)).toBeUndefined()
  })
})
