import { useLayoutEffect, useRef, type RefObject } from "react"
import { reducedMotion } from "../adapters/motion-preference"
import { dropLean, dropShape } from "./model/drop-shape"
import {
  isQuick,
  restedFor,
  shownDepth,
  swipeFeel,
  type PageSwipe,
  type PageSwipeEvent,
  type SwipeDirection,
} from "./model/page-swipe"
import { stepSpring, still, type Spring } from "./model/spring"

export interface SwipeParts {
  layer: HTMLElement | null
  drop: SVGSVGElement | null
  skin: SVGPathElement | null
  arrow: SVGPathElement | null
  list: HTMLElement | null
  rows: HTMLElement | null
  light: HTMLElement | null
  fill: HTMLElement | null
}

export const swipeList = {
  row: 30,
  width: 248,
  pad: 5,
  most: 6,
  inset: 14,
  margin: 10,
} as const

interface Drawing {
  readonly pull: Spring
  readonly open: Spring
  readonly full: Spring
  readonly light: Spring
  readonly offset: Spring
  readonly direction: SwipeDirection
  readonly can: boolean
  readonly first: number
  readonly shown: number
  readonly alone: boolean
  readonly behind: boolean
  readonly was: PageSwipe["kind"]
  readonly at: number
}

const within = (value: number, least: number, most: number) =>
  Math.min(most, Math.max(least, value))

function begin(now: number): Drawing {
  return {
    pull: still(0),
    open: still(0),
    full: still(0),
    light: still(0),
    offset: still(0),
    direction: "back",
    can: true,
    first: 0,
    shown: 1,
    alone: false,
    behind: false,
    was: "rest",
    at: now,
  }
}

function draw(was: Drawing, swipe: PageSwipe, now: number, height: number): Drawing {
  const seconds = within((now - was.at) / 1_000, 0, 0.032)
  const calm = reducedMotion()
  const pulling = swipe.kind === "pull"
  const listing = swipe.kind === "list"
  const opened = listing && was.was !== "list"
  const direction = swipe.kind === "rest" ? was.direction : swipe.direction
  const turned = direction !== was.direction
  const can = pulling ? swipe.can[swipe.direction] : was.can
  const quick = pulling && isQuick(swipe, now)
  const ready = pulling && !quick && swipe.full !== null
  const depth = pulling ? shownDepth(swipe, now) : 0
  const behind =
    pulling && !calm && (quick || (was.behind && Math.abs(was.pull.at - depth) > 0.01))
  const pull = pulling
    ? behind && depth >= swipeFeel.hint
      ? stepSpring(was.pull, depth, seconds, 0.24, 0.72)
      : still(depth)
    : stepSpring(was.pull, listing ? 1 : 0, seconds, listing ? 0.3 : 0.2)
  const alone = listing
    ? was.alone || was.open.at > 0.7
    : was.alone && !pulling && pull.at >= 0.004
  const lean = ready ? dropLean * within(swipe.further / swipeFeel.further, 0, 1) : 0
  const openTo = listing || alone ? 1 : lean
  const left = was.alone && !alone
  const held = left || turned ? still(0) : was.open
  const open =
    calm && !pulling
      ? still(openTo)
      : stepSpring(held, openTo, seconds, listing ? 0.32 : 0.24, listing ? 0.86 : 1)
  const full = stepSpring(
    was.full,
    ready || listing ? 1 : 0,
    seconds,
    0.22,
    calm ? 1 : 0.6,
  )
  const shown = listing
    ? Math.min(
        swipe.pages.length,
        swipeList.most,
        Math.max(1, Math.floor((height - 24) / swipeList.row)),
      )
    : was.shown
  const kept = opened ? 0 : was.first
  const first = listing
    ? Math.min(Math.max(kept, swipe.at - shown + 1), swipe.at)
    : was.first
  const light = listing ? swipe.at : was.light.at
  const glide = (spring: Spring, to: number, response: number) =>
    opened || calm ? still(to) : stepSpring(spring, to, seconds, response)
  return {
    pull,
    open,
    full,
    light: glide(was.light, light, 0.2),
    offset: glide(was.offset, first, 0.24),
    direction,
    can,
    first,
    shown,
    alone,
    behind,
    was: swipe.kind,
    at: now,
  }
}

function paint(
  parts: SwipeParts,
  drawing: Drawing,
  swipe: PageSwipe,
  height: number,
  rested: number,
) {
  const { direction, alone, shown } = drawing
  const back = direction === "back"
  const pull = drawing.pull.at
  const open = within(drawing.open.at, 0, 1.06)
  const listing = swipe.kind === "list"
  const leaving = alone && !listing
  if (parts.layer) parts.layer.dataset.direction = direction
  if (parts.drop && parts.skin && parts.arrow) {
    const shape = dropShape({
      pull,
      full: within(drawing.full.at, 0, 1.1),
      open,
      middle: height / 2,
    })
    parts.drop.style.opacity = alone ? "0" : "1"
    parts.skin.setAttribute("d", shape.skin)
    parts.arrow.setAttribute("d", shape.arrow.line)
    const strength = drawing.can ? 0.5 + 0.5 * within(drawing.full.at, 0, 1) : 0.3
    parts.arrow.style.opacity = String(shape.arrow.shown * strength)
  }
  if (!parts.list) return
  const tall = shown * swipeList.row + swipeList.pad * 2
  const wide = 44 + (swipeList.width - 44) * open
  const high = 44 + (tall - 44) * open
  const rowAtMiddle = height / 2 + swipeList.row / 2 + swipeList.pad - tall
  const top = within(
    (height / 2 - 22) * (1 - open) + rowAtMiddle * open,
    swipeList.margin,
    Math.max(swipeList.margin, height - high - swipeList.margin),
  )
  const edge = leaving ? swipeList.inset - (1 - pull) * 24 : 12 + 2 * Math.min(open, 1)
  const seen = leaving
    ? within((pull - 0.3) * 1.6, 0, 1)
    : alone
      ? 1
      : within((open - dropLean) / 0.22, 0, 1)
  const box = parts.list.style
  box.opacity = String(seen)
  box.width = `${wide}px`
  box.height = `${high}px`
  box.borderRadius = `${22 + (15 - 22) * Math.min(open, 1)}px`
  box.transform = `translate(${back ? edge : -edge}px, ${top}px)`
  if (!parts.rows || !parts.light || !parts.fill) return
  parts.rows.style.opacity = String(within((open - 0.4) * 2.2, 0, 1))
  parts.rows.style.transform = `translateY(${drawing.offset.at * swipeList.row}px)`
  const nudge = listing ? within(swipe.carry / swipeFeel.row, -1, 1) * 5 : 0
  parts.light.style.transform = `translateY(${-drawing.light.at * swipeList.row + nudge}px)`
  if (listing) parts.fill.style.transform = `scaleX(${rested})`
}

export function usePageSwipeMotion(facts: {
  swipe: PageSwipe
  rest: number | null
  now: () => number
  send: (event: PageSwipeEvent) => void
  parts: RefObject<SwipeParts>
  onDepth: (depth: number, direction: SwipeDirection) => void
  onGone: () => void
}) {
  const latest = useRef(facts)
  useLayoutEffect(() => {
    latest.current = facts
  })
  useLayoutEffect(() => {
    let drawing = begin(latest.current.now())
    let frame = 0
    const next = () => {
      const { swipe, rest, now, send, parts, onDepth, onGone } = latest.current
      const at = now()
      const height = parts.current.layer?.clientHeight ?? 0
      drawing = draw(drawing, swipe, at, height)
      paint(parts.current, drawing, swipe, height, restedFor(swipe, at, rest))
      onDepth(drawing.alone ? 0 : drawing.pull.at, drawing.direction)
      if (swipe.kind === "rest" && drawing.pull.at < 0.004) return onGone()
      if (swipe.kind === "list") send({ kind: "tick", now: at, rest })
      frame = requestAnimationFrame(next)
    }
    next()
    return () => cancelAnimationFrame(frame)
  }, [])
}
