import type { Point } from "./card-page"

export interface PenPath {
  readonly from: Point
  readonly to: Point
  readonly length: number
}

export interface PenWork {
  readonly paths: readonly PenPath[]
  readonly tip: Point | null
  readonly mouse: Point | null
  readonly isWriting: boolean
}

interface Leg {
  readonly does: "goes" | "draws" | "rests" | "leaves"
  readonly to: Point
  readonly since: number
  readonly ms: number
}

export interface Pen {
  readonly at: Point | null
  readonly drawn: number
  readonly leg: Leg | null
}

export interface PenShown {
  readonly pen: Pen
  readonly at: Point | null
  readonly drawing: number
  readonly opacity: number
  readonly isDone: boolean
}

const GO = { perPoint: 0.9, least: 90, most: 560 }
const DRAW = { perPoint: 1.1, least: 130, most: 620 }
const REST_MS = 500
const LEAVE_MS = 220
const ARC = 0.1
const WAITING = 2
const HURRY = 0.35

export const noPen: Pen = { at: null, drawn: 0, leg: null }

const isSame = (one: Point, other: Point) => one.x === other.x && one.y === other.y

const takes = (length: number, { perPoint, least, most }: typeof GO) =>
  Math.min(most, Math.max(least, length * perPoint))

function next(pen: Pen, work: PenWork, since: number): Pen {
  const { paths, tip, mouse, isWriting } = work
  const path = paths[pen.drawn]
  const to = path?.from ?? tip
  if (to) {
    const at = pen.at ?? mouse ?? to
    const hurry = 1 + HURRY * Math.max(0, paths.length - pen.drawn - WAITING)
    if (!isSame(at, to)) {
      const ms = takes(Math.hypot(to.x - at.x, to.y - at.y), GO) / hurry
      return { ...pen, at, leg: { does: "goes", to, since, ms } }
    }
    if (!path) return { ...pen, at }
    const ms = takes(path.length, DRAW) / hurry
    return { ...pen, at, leg: { does: "draws", to: path.to, since, ms } }
  }
  if (!pen.at || isWriting) return pen
  return { ...pen, leg: { does: "rests", to: pen.at, since, ms: REST_MS } }
}

function after(pen: Pen, { does, to, since, ms }: Leg, work: PenWork): Pen {
  const end = since + ms
  if (does === "goes") return next({ ...pen, at: to, leg: null }, work, end)
  if (does === "draws")
    return next({ at: to, drawn: pen.drawn + 1, leg: null }, work, end)
  const isCalled = work.isWriting || work.tip || pen.drawn < work.paths.length
  if (isCalled) return next({ ...pen, leg: null }, work, end)
  return does === "rests"
    ? { ...pen, leg: { does: "leaves", to, since: end, ms: LEAVE_MS } }
    : { ...pen, at: null, leg: null }
}

const eased = (part: number) => part * part * (3 - 2 * part)

export function penAt(before: Pen, work: PenWork, now: number): PenShown {
  let pen =
    before.drawn > work.paths.length
      ? { ...before, drawn: work.paths.length, leg: null }
      : before
  if (!pen.leg) pen = next(pen, work, now)
  while (pen.leg && now >= pen.leg.since + pen.leg.ms) pen = after(pen, pen.leg, work)
  const { at, leg } = pen
  if (!at || !leg) return { pen, at, drawing: 0, opacity: at ? 1 : 0, isDone: true }
  const part = eased(Math.max(0, now - leg.since) / leg.ms)
  const shown = { pen, at, drawing: 0, opacity: 1, isDone: false }
  if (leg.does === "draws") return { ...shown, drawing: part }
  if (leg.does === "leaves") return { ...shown, opacity: 1 - part }
  const bend = ARC * 4 * part * (1 - part)
  const [across, down] = [leg.to.x - at.x, leg.to.y - at.y]
  return {
    ...shown,
    at: {
      x: at.x + across * part + down * bend,
      y: at.y + down * part - across * bend,
    },
  }
}
