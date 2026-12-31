import type { Spot } from "./asked"
import { turned, turnedBack, turnOf, turns, type Screen, type Turn } from "./turned"

const duoScale = 3
const phoneShape = 0.6

export interface Reading {
  readonly shown: Shown
  readonly isSystem: boolean
  readonly sideways: Turn | undefined
}

export interface Box {
  readonly x: number
  readonly y: number
  readonly w: number
  readonly h: number
}

export interface Shown {
  readonly width: number
  readonly height: number
}

const isWide = ({ width, height }: Shown) => width > height

const isTurnedByIos = (screen: Screen) =>
  isWide(screen) ||
  (screen.hingeDegrees === undefined && screen.width / screen.height >= phoneShape)

export function appTurnOf(
  screen: Screen,
  { shown, isSystem, sideways }: Reading,
): Turn | undefined {
  if (isTurnedByIos(screen)) return turnOf(screen)
  if (isSystem) return 0
  const said = turns.get(screen.orientation ?? "") ?? 0
  if (screen.hingeDegrees !== undefined) return said
  if (!isWide(shown)) return 0
  if (said === 180) return sideways
  return said === 0 ? undefined : said
}

const across = (turn: Turn, { width, height }: Shown): Shown =>
  turn % 180 === 0 ? { width, height } : { width: height, height: width }

function pointsOf(screen: Screen, { shown }: Reading): Shown {
  if (screen.hingeDegrees !== undefined)
    return { width: screen.width / duoScale, height: screen.height / duoScale }
  return isWide(shown) === isWide(screen) ? shown : across(90, shown)
}

function marginOf(room: Shown, { shown, isSystem }: Reading): Spot {
  const isWhole =
    Math.abs(room.width * room.height - shown.width * shown.height) <
    room.width + room.height
  if (isSystem || isWhole) return { x: 0, y: 0 }
  return {
    x: Math.max(0, (room.width - shown.width) / 2),
    y: Math.max(0, (room.height - shown.height) / 2),
  }
}

export function seenAt(screen: Screen, reading: Reading, { x, y, w, h }: Box): Box {
  const isTold = isTurnedByIos(screen)
  const turn = appTurnOf(screen, reading) ?? turnOf(screen)
  const room = isTold ? reading.shown : across(turn, pointsOf(screen, reading))
  const margin = isTold ? { x: 0, y: 0 } : marginOf(room, reading)
  const corner = (left: number, top: number) =>
    turnedBack(
      turnOf(screen),
      turned(turn, {
        x: part((left + margin.x) / room.width),
        y: part((top + margin.y) / room.height),
      }),
    )
  const [one, other] = [corner(x, y), corner(x + w, y + h)]
  const left = part(Math.min(one.x, other.x))
  const top = part(Math.min(one.y, other.y))
  return {
    x: left,
    y: top,
    w: part(Math.max(one.x, other.x) - left),
    h: part(Math.max(one.y, other.y) - top),
  }
}

const part = (length: number) =>
  Math.round(Math.min(1, Math.max(0, length)) * 10_000) / 10_000
