import type { ChatCardPlace } from "./chat-card-mark"

export interface Rect {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

export interface Size {
  readonly width: number
  readonly height: number
}

export type CardAnchor =
  | { readonly place: Exclude<ChatCardPlace, "text" | "pointer">; readonly at: Rect }
  | {
      readonly place: "pointer"
      readonly at: Rect
      readonly titleRight: number
      readonly pointer: number | null
    }
  | {
      readonly place: "text"
      readonly at: Rect
      readonly textRight: number
      readonly linksRight: number
    }

export interface CardPlace {
  readonly x: number
  readonly y: number
  readonly origin: string
}

export const cardMargin = 8
const rowPadding = 6
const pointerGap = 20
const pointerRoom = 12

const fit = (value: number, low: number, high: number) =>
  Math.max(low, Math.min(value, high))

export function placeChatCard(
  anchor: CardAnchor,
  card: Size,
  window: Size,
): CardPlace | null {
  const spot = wanted(anchor, card, window)
  if (spot === null) return null
  return {
    origin: spot.origin,
    x: fit(
      spot.x,
      cardMargin,
      Math.max(cardMargin, window.width - card.width - cardMargin),
    ),
    y: fit(
      spot.y,
      cardMargin,
      Math.max(cardMargin, window.height - card.height - cardMargin),
    ),
  }
}

function wanted(
  anchor: CardAnchor,
  { width, height }: Size,
  window: Size,
): CardPlace | null {
  const { at } = anchor
  const beside = { y: at.top - rowPadding, origin: "left 20px" }
  const fits = (x: number) => x + width <= window.width - cardMargin
  const under = (x: number): CardPlace => {
    const y = at.bottom + rowPadding
    const above = at.top - rowPadding - height
    return y + height > window.height - cardMargin && above >= cardMargin
      ? { x, y: above, origin: "24px bottom" }
      : { x, y, origin: "24px top" }
  }
  switch (anchor.place) {
    case "side": {
      const x = at.right + 8
      return fits(x) ? { ...beside, x } : null
    }
    case "under":
      return under(at.left)
    case "text": {
      const x = [anchor.textRight + 16, anchor.linksRight + 14].find(fits)
      return x === undefined ? under(at.left - rowPadding) : { ...beside, x }
    }
    case "pointer": {
      const { pointer } = anchor
      const clear = Math.max(pointer ?? 0, anchor.titleRight) + pointerGap
      const inRow = Math.min(clear, at.right - width)
      const first = clear + width > at.right - cardMargin ? inRow : clear
      if (pointer === null) return { ...beside, x: first }
      const after = [first, clear, pointer + pointerGap].find(
        (x) => x >= pointer + pointerRoom && fits(x),
      )
      if (after !== undefined) return { ...beside, x: after }
      const before = pointer - width - pointerGap
      return before >= cardMargin ? { ...beside, x: before, origin: "right 20px" } : null
    }
  }
}

export interface Point {
  readonly x: number
  readonly y: number
}

export interface Way {
  readonly from: Point
  readonly toCard: boolean
}

const strideLength = 3

export function followWay(way: Way | null, to: Point, card: Rect | null): Way {
  if (way === null || card === null) return { from: to, toCard: false }
  const { from } = way
  if (Math.hypot(to.x - from.x, to.y - from.y) < strideLength) return way
  return { from: to, toCard: leadsTo(from, to, card) }
}

function leadsTo(from: Point, to: Point, card: Rect): boolean {
  const across = to.x - from.x
  const down = to.y - from.y
  const meets = (steps: number, start: number, by: number, low: number, high: number) =>
    steps >= 0 && start + steps * by >= low && start + steps * by <= high
  const edge = across > 0 ? card.left : card.right
  if (across !== 0 && meets((edge - to.x) / across, to.y, down, card.top, card.bottom))
    return true
  const side = down > 0 ? card.top : card.bottom
  return down !== 0 && meets((side - to.y) / down, to.x, across, card.left, card.right)
}

export function betweenThem(point: Point, at: Rect, card: Rect): boolean {
  const slack = 5
  const gapTop = Math.min(at.bottom, card.bottom)
  const gapBottom = Math.max(at.top, card.top)
  if (gapTop <= gapBottom)
    return (
      point.y >= gapTop &&
      point.y <= gapBottom &&
      point.x >= Math.max(at.left, card.left) - slack &&
      point.x <= Math.min(at.right, card.right) + slack
    )
  return (
    point.x >= Math.min(at.left, card.left) &&
    point.x <= Math.max(at.right, card.right) &&
    point.y >= at.top - slack &&
    point.y <= at.bottom + slack
  )
}
