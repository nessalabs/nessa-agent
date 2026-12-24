import { stepSpring, still, type Spring } from "./spring"

export type SwipeDirection = "back" | "forward"

export interface TrailPage {
  readonly url: string
  readonly title: string
}

export type Trails = Readonly<Record<SwipeDirection, readonly TrailPage[] | null>>
export type Ways = Readonly<Record<SwipeDirection, boolean>>

export type PageSwipe =
  | { readonly kind: "rest" }
  | {
      readonly kind: "pull"
      readonly since: number
      readonly hint: number
      readonly x: number
      readonly direction: SwipeDirection
      readonly can: Ways
      readonly trails: Trails
      readonly full: number | null
      readonly further: number
    }
  | {
      readonly kind: "list"
      readonly direction: SwipeDirection
      readonly pages: readonly TrailPage[]
      readonly at: number
      readonly down: boolean
      readonly over: boolean
      readonly since: number
      readonly carry: number
      readonly away: number
      readonly stepped: number
      readonly ended: boolean
    }

export type PageSwipeEvent =
  | {
      readonly kind: "began"
      readonly dx: number
      readonly dy: number
      readonly from: number
      readonly can: Ways
      readonly now: number
    }
  | {
      readonly kind: "moved"
      readonly dx: number
      readonly dy: number
      readonly now: number
    }
  | { readonly kind: "lifted"; readonly now: number }
  | { readonly kind: "cancelled"; readonly now: number }
  | {
      readonly kind: "trail"
      readonly direction: SwipeDirection
      readonly pages: readonly TrailPage[]
    }
  | { readonly kind: "step"; readonly by: 1 | -1; readonly now: number }
  | { readonly kind: "notch"; readonly by: 1 | -1; readonly now: number }
  | { readonly kind: "hovered"; readonly at: number; readonly now: number }
  | { readonly kind: "left"; readonly now: number }
  | { readonly kind: "chosen"; readonly at: number | null }
  | { readonly kind: "tick"; readonly now: number; readonly rest: number | null }
  | { readonly kind: "closed" }

export type SwipeTap = "full" | "list" | "row" | "end"

export interface SwipeGo {
  readonly direction: SwipeDirection
  readonly steps: number
  readonly page: TrailPage | null
}

export interface PageSwipeStep {
  readonly next: PageSwipe
  readonly tap: SwipeTap | null
  readonly go: SwipeGo | null
}

export const swipeFeel = {
  pull: 70,
  slack: 56,
  quickMs: 220,
  hint: 0.45,
  most: 105,
  growMs: 280,
  further: 50,
  row: 36,
  rowMs: 130,
  away: 42,
} as const

export const noSwipe: PageSwipe = { kind: "rest" }

type Pull = Extract<PageSwipe, { kind: "pull" }>
type List = Extract<PageSwipe, { kind: "list" }>

function step(
  next: PageSwipe,
  { tap = null, go = null }: { tap?: SwipeTap | null; go?: SwipeGo | null } = {},
): PageSwipeStep {
  return { next, tap, go }
}

const sign = (direction: SwipeDirection) => (direction === "back" ? 1 : -1)
const within = (value: number, least: number, most: number) =>
  Math.min(most, Math.max(least, value))

export function stepSwipe(now: PageSwipe, event: PageSwipeEvent): PageSwipeStep {
  if (event.kind === "began" && now.kind !== "list") {
    const x = event.from * event.dx < 0 ? 0 : event.from
    const caught = {
      x,
      direction: event.from < 0 ? "forward" : "back",
      can: event.can,
    } as const
    return pulled(
      {
        kind: "pull",
        since: event.now,
        hint: Math.max(swipeFeel.hint, x === 0 ? 0 : pullDepth(caught)),
        x,
        direction: x + event.dx < 0 ? "forward" : "back",
        can: event.can,
        trails: { back: null, forward: null },
        full: null,
        further: 0,
      },
      event,
    )
  }
  switch (now.kind) {
    case "rest":
      return step(now)
    case "pull":
      return pulling(now, event)
    case "list":
      return listing(now, event)
  }
}

function pulling(now: Pull, event: PageSwipeEvent): PageSwipeStep {
  switch (event.kind) {
    case "moved":
      return pulled(now, event)
    case "lifted":
      return now.full === null
        ? step(noSwipe)
        : step(noSwipe, { go: { direction: now.direction, steps: 1, page: null } })
    case "cancelled":
    case "closed":
      return step(noSwipe)
    case "trail": {
      const some = event.pages.length > 0
      const spent = !some && event.direction === now.direction
      return step({
        ...now,
        can: { ...now.can, [event.direction]: some },
        trails: { ...now.trails, [event.direction]: event.pages },
        ...(spent ? { full: null, further: 0 } : {}),
      })
    }
    default:
      return step(now)
  }
}

function pulled(
  was: Pull,
  { dx, now }: { readonly dx: number; readonly now: number },
): PageSwipeStep {
  const x = within(was.x + dx, -swipeFeel.most, swipeFeel.most)
  const direction = x === 0 ? was.direction : x > 0 ? "back" : "forward"
  const turned = direction !== was.direction
  const next = { ...was, x, direction }
  const fresh = { ...next, full: null, further: 0 }
  if (!was.can[direction] || Math.abs(x) < swipeFeel.slack) return step(fresh)
  if (was.full === null || turned)
    return Math.abs(x) < swipeFeel.pull
      ? step(fresh)
      : step({ ...fresh, full: now }, { tap: "full" })
  const shown = Math.max(was.full, was.since + swipeFeel.quickMs)
  if (now - shown <= swipeFeel.growMs) return step(next)
  const further = within(was.further + dx * sign(direction), 0, swipeFeel.further)
  const pages = was.trails[direction]
  if (further < swipeFeel.further || !pages?.length) return step({ ...next, further })
  return step(
    {
      kind: "list",
      direction,
      pages,
      at: 0,
      down: true,
      over: false,
      since: now,
      carry: 0,
      away: 0,
      stepped: now,
      ended: false,
    },
    { tap: "list" },
  )
}

function listing(now: List, event: PageSwipeEvent): PageSwipeStep {
  switch (event.kind) {
    case "began":
      return dragged({ ...now, down: true, over: false, carry: 0, away: 0 }, event)
    case "moved":
      return now.down ? dragged(now, event) : step(now)
    case "lifted":
    case "cancelled":
      return step({ ...now, down: false, since: event.now, carry: 0, away: 0 })
    case "step":
      return stepped(now, event.by, event.now)
    case "notch":
      return event.now - now.stepped < swipeFeel.rowMs
        ? step(now)
        : stepped({ ...now, over: false }, event.by, event.now)
    case "hovered":
      if (now.down || !Object.hasOwn(now.pages, event.at)) return step(now)
      return step({ ...now, at: event.at, over: true, ended: false, since: event.now })
    case "left":
      return step(now.over ? { ...now, over: false, since: event.now } : now)
    case "chosen":
      return opened(now, event.at ?? now.at)
    case "tick":
      return now.down || now.over || event.rest === null
        ? step(now)
        : event.now - now.since < event.rest
          ? step(now)
          : opened(now, now.at)
    case "closed":
      return step(noSwipe)
    case "trail":
      return step(now)
  }
}

function dragged(
  now: List,
  event: { readonly dx: number; readonly dy: number; readonly now: number },
): PageSwipeStep {
  const away = Math.max(
    0,
    now.away - event.dx * sign(now.direction) - Math.abs(event.dy) / 2,
  )
  if (away > swipeFeel.away) return step(noSwipe)
  if (event.now - now.stepped < swipeFeel.rowMs) return step({ ...now, away, carry: 0 })
  const carry = now.carry + event.dy
  return Math.abs(carry) < swipeFeel.row
    ? step({ ...now, away, carry })
    : stepped({ ...now, away }, carry < 0 ? 1 : -1, event.now)
}

function stepped(now: List, by: 1 | -1, at: number): PageSwipeStep {
  const row = within(now.at + by, 0, now.pages.length - 1)
  const next = { ...now, at: row, carry: 0, stepped: at, since: at }
  return row === now.at
    ? step({ ...next, ended: true }, { tap: now.ended ? null : "end" })
    : step({ ...next, ended: false }, { tap: "row" })
}

function opened(now: List, at: number): PageSwipeStep {
  if (!Object.hasOwn(now.pages, at)) return step(now)
  const page = now.pages[at]
  return page
    ? step(noSwipe, { go: { direction: now.direction, steps: at + 1, page } })
    : step(now)
}

export function restedFor(swipe: PageSwipe, now: number, rest: number | null): number {
  return swipe.kind === "list" && !swipe.down && !swipe.over && rest
    ? within((now - swipe.since) / rest, 0, 1)
    : 0
}

export function pullDepth(swipe: Pick<Pull, "x" | "direction" | "can">): number {
  const far = Math.abs(swipe.x) / swipeFeel.pull
  if (!swipe.can[swipe.direction]) return 0.8 * (1 - Math.exp(-far * 1.1))
  return far <= 1 ? 1 - (1 - far) ** 2.2 : 1 + (far - 1) * 0.3
}

export const isQuick = (swipe: Pull, now: number): boolean =>
  now - swipe.since < swipeFeel.quickMs

export interface DrawnPull {
  readonly pull: Spring
  readonly behind: boolean
  readonly direction: SwipeDirection
}

export function drawPull(
  was: DrawnPull,
  swipe: Pull,
  now: number,
  seconds: number,
  calm: boolean,
): DrawnPull {
  const { direction } = swipe
  const depth = pullDepth(swipe)
  const from = was.direction === direction ? was.pull : still(0)
  const capped = isQuick(swipe, now) && depth > swipe.hint
  const there = Math.abs(from.at - depth) < 0.01 && Math.abs(from.speed) < 0.2
  if (!capped && (!was.behind || there))
    return { pull: still(depth), behind: false, direction }
  const to = capped ? swipe.hint : depth
  return {
    pull: stepSpring(from, to, seconds, 0.24, calm ? 1 : 0.72),
    behind: true,
    direction,
  }
}

export function pullOf(depth: number, direction: SwipeDirection): number {
  const far = 1 - (1 - within(depth, 0, 1)) ** (1 / 2.2)
  return far * swipeFeel.pull * sign(direction)
}
