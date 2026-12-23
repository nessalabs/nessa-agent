import { describe, expect, it } from "vitest"
import {
  checkReachable,
  reachableStates,
} from "../../../../src/desktop/model/check-reachable"
import {
  canOpen,
  canTake,
  connected,
  ended,
  FOLLOW_ROOM,
  left,
  lost,
  newFollow,
  opened,
  opensAfter,
  pauseMs,
  received,
  rested,
  stateOf,
  steady,
  take,
  thrown,
  type Follow,
  type Part,
} from "./follow"

type Row = readonly [row: number, change: number]
type Rows = readonly number[]

interface World {
  readonly rows: Rows
  readonly scope: number
  readonly faults: number
  readonly allowed: boolean
  readonly served: { readonly place: Place } | undefined
  readonly wire: Part<Row> | "again" | "refused" | undefined
  readonly follow: Follow<Row, "refused">
  readonly shown: Rows
  readonly lastTaken: { readonly start: boolean; readonly complete: boolean } | undefined
  readonly threw: boolean
  readonly dropped: boolean
}

interface Place {
  readonly scope: number
  readonly bound: number
  readonly last: number
  readonly starting: boolean
}

type Action =
  | "write 0"
  | "write 1"
  | "replace"
  | "revoke"
  | "lose"
  | "connect"
  | "open"
  | "send"
  | "refuse"
  | "let go"
  | "rest"
  | "receive"
  | "take"
  | "throw"

const ACTIONS: readonly Action[] = [
  "write 0",
  "write 1",
  "replace",
  "revoke",
  "lose",
  "connect",
  "open",
  "send",
  "refuse",
  "let go",
  "rest",
  "receive",
  "take",
  "throw",
]

const NOWHERE: Place = { scope: 0, bound: 0, last: 0, starting: false }
const MAX_CHANGE = 4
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
  lastTaken: undefined,
  threw: false,
  dropped: false,
})

function tell(
  world: World,
  placesInAStart: boolean,
): { part: Part<Row>; place: Place } | undefined {
  if (!world.served) return undefined
  const { rows, scope } = world
  const asked = world.served.place
  const whole = asked.scope !== scope
  const from = whole
    ? { scope, bound: headOf(rows), last: headOf(rows) + 1, starting: true }
    : asked
  const walk = (at: Place) =>
    rows.flatMap((change, row) =>
      change < at.last && change <= at.bound ? [[row, change] as const] : [],
    )
  const later = (at: Place) =>
    rows.flatMap((change, row) => (change > at.bound ? [[row, change] as const] : []))
  const newest = walk(from)
    .slice()
    .sort((a, b) => b[1] - a[1])[0]
  const oldest = later(from)
    .slice()
    .sort((a, b) => a[1] - b[1])[0]
  const change = newest ?? oldest
  if (!change && !from.starting) return undefined
  const next = newest
    ? { ...from, last: newest[1] }
    : { ...from, last: 0, bound: oldest ? oldest[1] : from.bound }
  const more = walk(next).length + later(next).length > 0
  const place = { ...next, starting: from.starting && more }
  const says = placesInAStart || !place.starting
  return {
    place,
    part: {
      ...(change ? { change } : {}),
      ...(whole ? { whole } : {}),
      ...(more ? { more } : {}),
      ...(says ? { place: JSON.stringify(place) } : {}),
    },
  }
}

function stepWith(placesInAStart: boolean) {
  return (world: World, action: Action): World | undefined => {
    const { follow, faults } = world
    if (follow.phase.at === "over") return undefined
    const fault = { ...world, faults: faults - 1 }
    switch (action) {
      case "write 0":
      case "write 1": {
        const head = headOf(world.rows)
        if (head >= MAX_CHANGE) return undefined
        const row = action === "write 0" ? 0 : 1
        return { ...world, rows: world.rows.map((at, i) => (i === row ? head + 1 : at)) }
      }
      case "replace":
        return faults > 0 ? { ...fault, scope: world.scope + 1, rows: [2, 1] } : undefined
      case "revoke":
        return faults > 0 && world.allowed ? { ...fault, allowed: false } : undefined
      case "lose":
        return faults > 0 && follow.connected
          ? { ...fault, served: undefined, wire: undefined, follow: lost(follow) }
          : undefined
      case "connect":
        return follow.connected ? undefined : { ...world, follow: connected(follow) }
      case "open":
        return canOpen(follow)
          ? {
              ...world,
              follow: opened(follow),
              wire: undefined,
              served: { place: read(opensAfter(follow)) },
            }
          : undefined
      case "send": {
        if (world.wire || !world.allowed) return undefined
        const told = tell(world, placesInAStart)
        return told && { ...world, wire: told.part, served: { place: told.place } }
      }
      case "refuse":
        return world.served && !world.wire && !world.allowed
          ? { ...world, wire: "refused", served: undefined }
          : undefined
      case "let go":
        return faults > 0 && world.served && !world.wire
          ? { ...fault, wire: "again", served: undefined }
          : undefined
      case "rest":
        return follow.phase.at === "between" && follow.phase.resting
          ? { ...world, follow: rested(follow) }
          : undefined
      case "receive": {
        if (!world.wire) return undefined
        const rest = { ...world, wire: undefined }
        if (world.wire === "again") {
          return { ...rest, follow: ended(follow, follow.open, { again: true }) }
        }
        if (world.wire === "refused") {
          const ending = { again: false, refusal: "refused" } as const
          return { ...rest, follow: ended(follow, follow.open, ending) }
        }
        const next = received(follow, follow.open, world.wire)
        return {
          ...rest,
          follow: next.follow,
          ...(next.stop ? { served: undefined } : {}),
        }
      }
      case "take": {
        const next = take(follow)
        if (!next) return undefined
        const shown = next.taken.start ? [0, 0] : [...world.shown]
        for (const [row, change] of next.taken.changes) shown[row] = change
        return {
          ...world,
          follow: next.follow,
          shown,
          lastTaken: { start: next.taken.start, complete: !next.follow.starting },
        }
      }
      case "throw": {
        const next = thrown(follow)
        return (
          next && { ...world, follow: next.follow, threw: true, dropped: canTake(follow) }
        )
      }
    }
  }
}

const WORKS: readonly Action[] = [
  "connect",
  "open",
  "send",
  "refuse",
  "rest",
  "receive",
  "take",
  "throw",
]
const comparable = (world: World) =>
  JSON.stringify({ ...world, follow: { ...world.follow, open: 0, tries: 0 } })

const invariantsFor = (step: ReturnType<typeof stepWith>) => [
  {
    name: "ends up to date",
    check: (world: World) =>
      WORKS.some((action) => step(world, action) !== undefined) ||
      world.threw ||
      JSON.stringify(world.shown) === JSON.stringify(world.rows),
  },
  {
    name: "waits for no more than its room",
    check: (world: World) => (world.follow.waiting?.used ?? 0) <= world.follow.room,
  },
  {
    name: "throws only what the gateway refused, after everything was taken",
    check: (world: World) => !world.threw || (!world.allowed && !world.dropped),
  },
  {
    name: "says live only for a complete copy",
    check: (world: World) =>
      stateOf(world.follow).state !== "live" ||
      canTake(world.follow) ||
      world.shown.every((change) => change > 0),
  },
  {
    name: "gives a later start in one piece",
    check: (world: World) =>
      !world.follow.shownWhole ||
      world.lastTaken === undefined ||
      world.lastTaken.complete,
  },
]

describe("every state a follow can reach", () => {
  for (const [name, placesInAStart, room] of [
    ["[FOLLOW-007|test|every-state-with-places] with a place in every part", true, 1],
    ["[FOLLOW-007|test|every-state-with-room-for-two] with room for two", true, 2],
    [
      "[FOLLOW-007|test|every-state-with-late-places] with a place only at the end of a start",
      false,
      1,
    ],
  ] as const) {
    it(name, () => {
      const step = stepWith(placesInAStart)
      const result = checkReachable({
        initial: initial(room, 2),
        actions: ACTIONS,
        step,
        key: comparable,
        maxStates: 400_000,
        invariants: invariantsFor(step),
      })
      expect(result.violation).toBeUndefined()
      expect(result.truncated).toBe(false)
      expect(result.visited).toBeGreaterThan(1_000)
    })
  }

  it("reaches a refusal, a live follow and a start that is held back", () => {
    const { states } = reachableStates({
      initial: initial(1, 2),
      actions: ACTIONS,
      step: stepWith(true),
      key: comparable,
      maxStates: 400_000,
    })
    expect(states.some(({ state }) => state.threw)).toBe(true)
    expect(states.some(({ state }) => stateOf(state.follow).state === "live")).toBe(true)
    expect(
      states.some(
        ({ state }) => state.follow.waiting !== undefined && !canTake(state.follow),
      ),
    ).toBe(true)
  })
})

const following = (after?: string) =>
  opened(newFollow<number, string>({ connected: true, ...(after ? { after } : {}) }))

describe("one follow", () => {
  it("[FOLLOW-007|test|slow-caller] keeps sixteen changes and stops at the next", () => {
    let follow = following("a")
    for (let i = 1; i <= FOLLOW_ROOM; i += 1) {
      const next = received(follow, 1, { change: i, place: `${i}` })
      expect(next.stop).toBe(false)
      follow = next.follow
    }
    const full = received(follow, 1, { change: 17, place: "17" })
    expect(full.stop).toBe(true)
    expect(canOpen(full.follow)).toBe(false)
    const drained = take(full.follow)
    expect(drained?.taken.changes).toHaveLength(FOLLOW_ROOM)
    expect(drained && canOpen(drained.follow)).toBe(true)
    expect(drained && opensAfter(drained.follow)).toBe("16")
  })

  it("counts a long start once", () => {
    let follow = following()
    for (let i = 0; i < 100; i += 1) {
      const next = received(follow, 1, {
        change: i,
        more: true,
        ...(i ? {} : { whole: true }),
      })
      expect(next.stop).toBe(false)
      follow = next.follow
    }
    expect(take(follow)?.taken.changes).toHaveLength(100)
  })

  it("drops a frame of an earlier open", () => {
    const again = opened(connected(lost(following("a"))))
    expect(received(again, 1, { change: 1, place: "1" }).follow).toBe(again)
    expect(ended(again, 1, { again: false, refusal: "no" })).toBe(again)
  })

  it("shows the first start as it comes and a later one whole", () => {
    const first = received(following(), 1, {
      change: 1,
      whole: true,
      more: true,
      place: "1",
    })
    expect(take(first.follow)?.taken).toEqual({ start: true, changes: [1] })
    expect(stateOf(first.follow).state).toBe("opening")
    const later = received(following("a"), 1, {
      change: 1,
      whole: true,
      more: true,
      place: "1",
    })
    expect(take(later.follow)).toBeUndefined()
    const whole = received(later.follow, 1, { change: 2, place: "2" })
    expect(take(whole.follow)?.taken).toEqual({ start: true, changes: [1, 2] })
  })

  it("[FOLLOW-007|test|cut-start] goes on inside a later start that was cut", () => {
    const part = received(following("a"), 1, {
      change: 1,
      whole: true,
      more: true,
      place: "1",
    })
    const cut = connected(lost(part.follow))
    expect(canOpen(cut)).toBe(true)
    expect(opensAfter(cut)).toBe("1")
    const rest = received(opened(cut), 2, { change: 2, place: "2" })
    expect(take(rest.follow)?.taken).toEqual({ start: true, changes: [1, 2] })
  })

  it("asks for a new start when a cut start has no place", () => {
    const part = received(following("a"), 1, { change: 1, whole: true, more: true })
    expect(opensAfter(lost(part.follow))).toBeUndefined()
  })

  it("tells that nothing changed while it was away", () => {
    const quiet = received(following("a"), 1, {})
    expect(stateOf(following("a")).state).toBe("catching up")
    expect(stateOf(quiet.follow).state).toBe("live")
    expect(canTake(quiet.follow)).toBe(false)
    expect(opensAfter(lost(quiet.follow))).toBe("a")
  })

  it("[FOLLOW-007|test|longer-waits] waits longer each time and starts over once steady", () => {
    let follow = following("a")
    const pauses: number[] = []
    for (let i = 1; i <= 8; i += 1) {
      follow = ended(follow, i, { again: true, code: "busy" })
      expect(stateOf(follow)).toEqual({ state: "waiting", code: "busy" })
      expect(canOpen(follow)).toBe(false)
      pauses.push(pauseMs(follow))
      follow = opened(rested(follow))
    }
    expect(pauses).toEqual([250, 500, 1000, 2000, 4000, 8000, 10_000, 10_000])
    expect(pauseMs(ended(steady(follow, 9), 9, { again: true }))).toBe(250)
  })

  it("stops on the gateway only while the gateway follows", () => {
    expect(left(following()).stop).toBe(true)
    expect(left(lost(following())).stop).toBe(false)
    expect(left(newFollow({ connected: true })).stop).toBe(false)
    expect(
      take(left(received(following(), 1, { change: 1 }).follow).follow),
    ).toBeUndefined()
  })
})
