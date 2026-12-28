import { describe, expect, it } from "vitest"
import { checkReachable } from "../../model/check-reachable"
import {
  drawPull,
  noSwipe,
  pullDepth,
  pullOf,
  restedFor,
  stepSwipe,
  swipeFeel,
  type DrawnPull,
  type PageSwipe,
  type PageSwipeEvent,
  type SwipeGo,
  type SwipeTap,
  type TrailPage,
} from "./page-swipe"
import { still } from "./spring"

const pages: readonly TrailPage[] = ["c", "b", "a"].map((name) => ({
  url: `https://${name}.test/`,
  title: name,
}))
const both = { back: true, forward: true }
const rest = 2_000
const noDrop: DrawnPull = { pull: still(0), behind: false, direction: "back" }

function play(events: readonly PageSwipeEvent[], from: PageSwipe = noSwipe) {
  let swipe = from
  const taps: SwipeTap[] = []
  const gone: SwipeGo[] = []
  for (const event of events) {
    const { next, tap, go } = stepSwipe(swipe, event)
    swipe = next
    if (tap) taps.push(tap)
    if (go) gone.push(go)
  }
  return { swipe, taps, gone }
}

const began = (now: number, can = both, dx = 0): PageSwipeEvent => ({
  kind: "began",
  dx,
  dy: 0,
  from: 0,
  can,
  now,
})
const moved = (now: number, dx: number, dy = 0): PageSwipeEvent => ({
  kind: "moved",
  dx,
  dy,
  now,
})
const lifted = (now: number): PageSwipeEvent => ({ kind: "lifted", now })
const tick = (now: number, wait: number | null = rest): PageSwipeEvent => ({
  kind: "tick",
  now,
  rest: wait,
})
const trail = (direction: "back" | "forward", rows = pages): PageSwipeEvent => ({
  kind: "trail",
  direction,
  pages: rows,
})
const openList: readonly PageSwipeEvent[] = [
  began(-swipeFeel.quickMs),
  trail("back"),
  moved(10, 75),
  moved(400, 30),
  moved(410, 30),
]
const letGo = play([...openList, lifted(500)]).swipe

describe("the arrow", () => {
  it("[PAGESWIPE-003|test] shows from the first point and changes nothing until it is full", () => {
    const { swipe, taps } = play([began(0), moved(8, 0.5)])
    expect(swipe.kind === "pull" && pullDepth(swipe)).toBeGreaterThan(0.01)
    expect(taps).toEqual([])
    expect(play([began(0), moved(8, 69), lifted(20)])).toEqual({
      swipe: noSwipe,
      taps: [],
      gone: [],
    })
  })

  const drawnFrames = (
    events: readonly PageSwipeEvent[],
    until: number,
    { start = 0, calm = false } = {},
  ) => {
    let drawn: DrawnPull = { pull: still(start), behind: false, direction: "back" }
    let swipe: PageSwipe = noSwipe
    const left = [...events]
    const depths: number[] = []
    for (let now = 0; now <= until; now += 16) {
      while (left[0] && "now" in left[0] && left[0].now <= now)
        swipe = play([left.shift() as PageSwipeEvent], swipe).swipe
      if (swipe.kind !== "pull") throw new Error("no arrow")
      drawn = drawPull(drawn, swipe, now, 0.016, calm)
      depths.push(drawn.pull.at)
    }
    return depths
  }
  const outward = Array.from({ length: 30 }, (_, at) => moved(16 * (at + 1), 6))
  const largestStep = (depths: readonly number[]) =>
    Math.max(...depths.slice(1).map((depth, at) => Math.abs(depth - (depths[at] ?? 0))))

  it("[PAGESWIPE-003|test] a quick swipe draws only a hint, and still goes one page", () => {
    const quick = drawnFrames([began(0), ...outward], swipeFeel.quickMs - 12)
    expect(Math.max(...quick)).toBeLessThan(swipeFeel.hint + 0.03)
    expect(Math.max(...quick)).toBeGreaterThan(swipeFeel.hint - 0.05)
    expect(play([began(0), moved(40, 90), lifted(100)])).toMatchObject({
      taps: ["full"],
      gone: [{ direction: "back", steps: 1, page: null }],
    })
  })

  it("[PAGESWIPE-003|test] held longer, the drop springs out to the fingers without a jump", () => {
    for (const calm of [false, true]) {
      const depths = drawnFrames([began(0), ...outward], 800, { calm })
      expect(depths.at(-1)).toBeGreaterThan(1)
      expect(largestStep(depths)).toBeLessThan(0.2)
    }
    const pop = drawnFrames([began(0), moved(16, 70)], 800)
    expect(Math.max(...pop)).toBeGreaterThan(1.01)
    expect(pop.at(-1)).toBe(1)
  })

  it("[PAGESWIPE-003|test] a slow pull is drawn where the fingers are from the start", () => {
    const slow = play([began(0), moved(100, 10)]).swipe
    if (slow.kind !== "pull") throw new Error("no arrow")
    const drawn = drawPull(noDrop, slow, 100, 0.016, false)
    expect(drawn).toEqual({ ...noDrop, pull: still(pullDepth(slow)) })
  })

  it("[PAGESWIPE-003|test] turned the other way, the drop starts from nothing on that side", () => {
    const out = play([began(0), moved(16, 60)]).swipe
    const over = play([moved(300, -61)], out).swipe
    if (over.kind !== "pull") throw new Error("no arrow")
    const was: DrawnPull = { pull: still(0.8), behind: true, direction: "back" }
    const drawn = drawPull(was, over, 300, 0.016, false)
    expect(drawn.direction).toBe("forward")
    expect(drawn.pull.at).toBeLessThan(0.05)
  })

  it("[PAGESWIPE-003|test] a drop caught on its way out never shrinks while pulled out", () => {
    const start = 0.85
    const caught = { ...began(0), from: pullOf(start, "back") } as PageSwipeEvent
    const pulls = Array.from({ length: 30 }, (_, at) => moved(16 * (at + 1), 1))
    const depths = drawnFrames([caught, ...pulls], 480, { start })
    expect(Math.min(...depths)).toBeGreaterThan(start - 0.01)
    expect(depths.at(-1)).toBeGreaterThan(0.95)
    expect(largestStep(depths)).toBeLessThan(0.1)
  })

  it("[PAGESWIPE-003|test] goes one page on letting go with it full, however long it was held", () => {
    for (const [dx, direction] of [
      [75, "back"],
      [-75, "forward"],
    ] as const) {
      const { gone, taps } = play([began(0), moved(8, dx), lifted(9_000)])
      expect(taps).toEqual(["full"])
      expect(gone).toEqual([{ direction, steps: 1, page: null }])
    }
  })

  it("[PAGESWIPE-003|test] pulled back in, it is empty again", () => {
    const { gone, taps } = play([began(0), moved(8, 75), moved(16, -25), lifted(20)])
    expect([gone, taps]).toEqual([[], ["full"]])
  })

  it("[PAGESWIPE-003|test] with no page that way it resists and never fills", () => {
    const only = { back: false, forward: true }
    const { swipe, taps } = play([began(0, only), moved(8, 500), moved(400, 500)])
    expect(taps).toEqual([])
    expect(swipe.kind === "pull" && pullDepth(swipe)).toBeLessThan(0.8)
    const late = play([began(0), moved(8, 75), trail("back", []), lifted(20)])
    expect(late.gone).toEqual([])
  })

  it("[PAGESWIPE-003|test] a swipe the other way starts from nothing, however far the last one was", () => {
    const { swipe } = play([
      { ...began(0), dx: -2, from: pullOf(1, "back") } as never,
      moved(8, -70),
    ])
    expect(swipe).toMatchObject({ kind: "pull", direction: "forward", full: 8 })
  })

  it("[PAGESWIPE-003|test] caught on its way out, it carries on from where it was drawn", () => {
    for (const depth of [0.2, 0.7, 1]) {
      const { swipe } = play([{ ...began(0), from: pullOf(depth, "forward") } as never])
      expect(swipe.kind === "pull" && swipe.direction).toBe("forward")
      expect(swipe.kind === "pull" && pullDepth(swipe)).toBeCloseTo(depth, 5)
    }
  })
})

describe("the list", () => {
  it("[PAGESWIPE-004|test] opens only by dragging further once the arrow has grown", () => {
    const fast = play([
      began(0),
      trail("back"),
      moved(8, 60),
      moved(16, 60),
      moved(24, 60),
    ])
    expect(fast.swipe.kind).toBe("pull")
    const held = play([began(0), trail("back"), moved(8, 75), moved(3_000, 0)])
    expect(held.swipe.kind).toBe("pull")
    const unseen = play([began(0), ...openList.slice(1)])
    expect(unseen.swipe.kind).toBe("pull")
    const opened = play(openList)
    expect(opened.swipe).toMatchObject({ kind: "list", at: 0, down: true, pages })
    expect(opened.taps).toEqual(["full", "list"])
  })

  it("[PAGESWIPE-004|test] one scroll steps one row, and the ends hold", () => {
    const up = play([moved(600, 0, -200), moved(610, 0, -200), moved(620, 0, -200)], {
      ...letGo,
      down: true,
    } as PageSwipe)
    expect([up.swipe.kind === "list" && up.swipe.at, up.taps]).toEqual([1, ["row"]])
    const end = play(
      [700, 900, 1_100, 1_300].map((now) => ({ kind: "step", by: 1, now })),
      letGo,
    )
    expect(end.taps).toEqual(["row", "row", "end"])
    expect(end.swipe.kind === "list" && end.swipe.at).toBe(2)
    const wheel = play(
      [700, 710, 720, 900].map((now) => ({ kind: "notch", by: 1, now })),
      letGo,
    )
    expect(wheel.swipe.kind === "list" && wheel.swipe.at).toBe(2)
  })
})

describe("opening a row", () => {
  it("[PAGESWIPE-005|test] waits for the chosen time on that one row", () => {
    expect(play([tick(2_499)], letGo).gone).toEqual([])
    const { gone, swipe } = play([tick(2_500)], letGo)
    expect(gone).toEqual([{ direction: "back", steps: 1, page: pages[0] }])
    expect(swipe).toBe(noSwipe)
    const stepped = play([{ kind: "step", by: 1, now: 2_400 }, tick(4_399)], letGo)
    expect(stepped.gone).toEqual([])
    expect(play([tick(4_400)], stepped.swipe).gone).toMatchObject([
      { steps: 2, page: pages[1] },
    ])
  })

  it("[PAGESWIPE-005|test] waits while fingers are down or a pointer is over it", () => {
    expect(play([began(600), tick(60_000)], letGo).gone).toEqual([])
    const over = play([{ kind: "hovered", at: 2, now: 600 }, tick(60_000)], letGo)
    expect(over.gone).toEqual([])
    expect(restedFor(over.swipe, 60_000, rest)).toBe(0)
    const left = play([{ kind: "left", now: 60_000 }, tick(61_999)], over.swipe)
    expect(left.gone).toEqual([])
    expect(restedFor(left.swipe, 61_000, rest)).toBe(0.5)
    expect(play([tick(62_000)], left.swipe).gone).toMatchObject([{ steps: 3 }])
  })

  it("[PAGESWIPE-005|test] opens at once on a click or Enter, and only so when nothing is counted", () => {
    expect(play([tick(1e9, null)], letGo).gone).toEqual([])
    expect(play([{ kind: "chosen", at: 2 }], letGo).gone).toMatchObject([{ steps: 3 }])
    expect(play([{ kind: "chosen", at: null }], letGo).gone).toMatchObject([{ steps: 1 }])
    expect(play([{ kind: "chosen", at: 9 }], letGo).gone).toEqual([])
  })
})

describe("closing the list", () => {
  it("[PAGESWIPE-006|test] closes without going anywhere", () => {
    const back = play([began(600), moved(610, -43)], letGo)
    expect([back.swipe, back.gone]).toEqual([noSwipe, []])
    const rest = play([moved(620, -400), lifted(630), tick(9_000)], back.swipe)
    expect([rest.swipe, rest.gone]).toEqual([noSwipe, []])
    expect(play([{ kind: "closed" }], letGo)).toEqual({
      swipe: noSwipe,
      taps: [],
      gone: [],
    })
  })
})

it("[PAGESWIPE-003|test] [PAGESWIPE-005|test] in every reachable state a page opens for one reason", () => {
  type World = {
    swipe: PageSwipe
    now: number
    down: boolean
    last: string
    went: SwipeGo | null
    was: PageSwipe
  }
  const acts = [
    "begin",
    "right",
    "left",
    "up",
    "lift",
    "cancel",
    "trail",
    "none",
    "wait",
    "hover",
    "leave",
    "click",
    "close",
  ] as const
  const eventOf = (act: (typeof acts)[number], now: number): PageSwipeEvent => {
    switch (act) {
      case "begin":
        return began(now)
      case "right":
        return moved(now, 52.5)
      case "left":
        return moved(now, -52.5)
      case "up":
        return moved(now, 0, -40)
      case "lift":
        return lifted(now)
      case "cancel":
        return { kind: "cancelled", now }
      case "trail":
        return trail("back", pages.slice(0, 2))
      case "none":
        return trail("back", [])
      case "wait":
        return tick(now)
      case "hover":
        return { kind: "hovered", at: 1, now }
      case "leave":
        return { kind: "left", now }
      case "click":
        return { kind: "chosen", at: 1 }
      case "close":
        return { kind: "closed" }
    }
  }
  const key = ({ swipe, now, down, last, went, was }: World) =>
    JSON.stringify([
      swipe.kind === "pull"
        ? {
            ...swipe,
            since: Math.min(now - swipe.since, 600),
            full: swipe.full === null ? null : Math.min(now - swipe.full, 300),
          }
        : swipe.kind === "list"
          ? {
              ...swipe,
              since: Math.min(now - swipe.since, rest),
              stepped: Math.min(now - swipe.stepped, swipeFeel.rowMs),
            }
          : swipe,
      down,
      last,
      went,
      was.kind,
    ])
  const result = checkReachable<World, (typeof acts)[number]>({
    initial: { swipe: noSwipe, now: 0, down: false, last: "", went: null, was: noSwipe },
    actions: acts,
    maxStates: 60_000,
    key,
    step: (world, act) => {
      if (act === "begin" ? world.down : false) return undefined
      if (["right", "left", "up", "lift", "cancel"].includes(act) && !world.down)
        return undefined
      const now = world.now + (act === "wait" ? 1_000 : 150)
      const { next, go } = stepSwipe(world.swipe, eventOf(act, now))
      return {
        swipe: next,
        now,
        down: act === "begin" || (world.down && act !== "lift" && act !== "cancel"),
        last: act,
        went: go,
        was: world.swipe,
      }
    },
    invariants: [
      {
        name: "nothing opens while fingers are down, but on a click",
        check: ({ went, down, last }) => !went || !down || last === "click",
      },
      {
        name: "an arrow opens one page and only on a lift with it full",
        check: ({ went, was, last }) =>
          !went ||
          was.kind !== "pull" ||
          (last === "lift" && was.full !== null && went.steps === 1),
      },
      {
        name: "a list opens a page only by rest or click",
        check: ({ went, was, last }) =>
          !went || was.kind !== "list" || last === "wait" || last === "click",
      },
      {
        name: "going anywhere ends the swipe",
        check: ({ went, swipe }) => !went || swipe.kind === "rest",
      },
      {
        name: "the row is always one of the pages",
        check: ({ swipe }) =>
          swipe.kind !== "list" || Object.hasOwn(swipe.pages, swipe.at),
      },
      {
        name: "a list comes only from a full arrow",
        check: ({ swipe, was }) =>
          swipe.kind !== "list" ||
          was.kind === "list" ||
          (was.kind === "pull" && was.full !== null),
      },
    ],
  })
  expect(result).toMatchObject({ ok: true, truncated: false })
  expect(result.visited).toBeGreaterThan(200)
})
