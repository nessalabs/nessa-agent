import type { Spot } from "./phone-inputs"
import { whole } from "./touch"

export interface Thing {
  readonly role: string
  readonly label?: string
  readonly value?: string
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

export interface Pointed {
  readonly at: Spot
  readonly thing?: Thing
}

export const readAgainMs = 1_000

const mostWords = 200

const areaOf = ({ width, height }: Thing) => width * height

const isWholeScreen = ({ width, height }: Thing) =>
  width >= whole * 0.98 && height >= whole * 0.98

const holds = ({ x, y, width, height }: Thing, at: Spot) =>
  at.x >= x && at.x <= x + width && at.y >= y && at.y <= y + height

const middleOf = ({ x, y, width, height }: Thing): Spot => ({
  x: Math.round(x + width / 2),
  y: Math.round(y + height / 2),
})

export const pointable = (things: readonly Thing[]): readonly Thing[] =>
  things.filter((thing) => areaOf(thing) > 0 && !isWholeScreen(thing))

export function pointedAt(things: readonly Thing[], at: Spot): Pointed {
  let thing: Thing | undefined
  for (const each of things)
    if (holds(each, at) && (!thing || areaOf(each) <= areaOf(thing))) thing = each
  return thing ? { at, thing } : { at }
}

const isSame = (one: Thing, other: Thing) =>
  one.role === other.role &&
  one.label === other.label &&
  one.x === other.x &&
  one.y === other.y &&
  one.width === other.width &&
  one.height === other.height

export function pointedStill(things: readonly Thing[], last: Pointed): Pointed {
  const { at, thing } = last
  const same = thing && things.find((each) => isSame(each, thing))
  return same ? { at, thing: same } : pointedAt(things, at)
}

export function pointedNext(
  things: readonly Thing[],
  from: Pointed | undefined,
  by: 1 | -1,
): Pointed | undefined {
  if (things.length === 0) return undefined
  const now = from?.thing ? things.indexOf(from.thing) : -1
  const next = now < 0 && by < 0 ? things.length - 1 : now + by
  const thing = things[(next + things.length) % things.length]
  return thing && { at: middleOf(thing), thing }
}

const short = (words: string) => {
  const said = words.replace(/\s+/g, " ").trim()
  const letters = [...said]
  return letters.length <= mostWords
    ? said
    : `${letters.slice(0, mostWords - 1).join("")}…`
}

const roleName = (role: string) => {
  const words = role
    .replace(/^AX/, "")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .trim()
    .toLowerCase()
  return words || "item"
}

export function nameOf({ thing }: Pointed): string {
  if (!thing) return "This place"
  const label = short(thing.label ?? "")
  const role = roleName(thing.role)
  return label ? `“${label}” ${role}` : `${role.charAt(0).toUpperCase()}${role.slice(1)}`
}

export function wordsOf(pointed: Pointed, phoneName: string): string {
  const { thing } = pointed
  const value = short(thing?.value ?? "")
  const { x, y } = thing ? middleOf(thing) : pointed.at
  return [
    `${thing ? nameOf(pointed) : "A place"} on the ${phoneName} simulator`,
    ...(value ? [`It holds “${value}”`] : []),
    `At x ${x}, y ${y}, in ten-thousandths of the screen`,
  ].join("\n")
}
