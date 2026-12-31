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

export interface ThingsThere {
  readonly items: readonly Thing[]
  readonly complete: boolean
}

export interface Pointed {
  readonly at: Spot
  readonly thing?: Thing
  readonly from: "place" | "list"
  readonly complete: boolean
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

export const nothingThere: ThingsThere = { items: [], complete: true }

export const pointable = ({ items, complete }: ThingsThere): ThingsThere => ({
  items: items.filter((thing) => areaOf(thing) > 0 && !isWholeScreen(thing)),
  complete,
})

export function pointedAt({ items, complete }: ThingsThere, at: Spot): Pointed {
  let thing: Thing | undefined
  for (const each of items)
    if (holds(each, at) && (!thing || areaOf(each) <= areaOf(thing))) thing = each
  return { at, from: "place", complete, ...(thing && { thing }) }
}

const isSame = (one: Thing, other: Thing) =>
  one.role === other.role &&
  one.label === other.label &&
  one.x === other.x &&
  one.y === other.y &&
  one.width === other.width &&
  one.height === other.height

export function pointedStill(there: ThingsThere, last: Pointed): Pointed {
  const { at, thing, from } = last
  const same = from === "list" && thing && there.items.find((each) => isSame(each, thing))
  return same ? { ...last, thing: same } : pointedAt(there, at)
}

export function pointedNext(
  { items, complete }: ThingsThere,
  from: Pointed | undefined,
  by: 1 | -1,
): Pointed | undefined {
  if (items.length === 0) return undefined
  const now = from?.thing ? items.indexOf(from.thing) : -1
  const next = now < 0 && by < 0 ? items.length - 1 : now + by
  const thing = items[(next + items.length) % items.length]
  return thing && { at: middleOf(thing), thing, from: "list", complete }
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

const isMaybeSmaller = ({ thing, from, complete }: Pointed) =>
  thing !== undefined && from === "place" && !complete

export function nameOf(pointed: Pointed): string {
  const { thing } = pointed
  if (!thing) return "This place"
  const label = short(thing.label ?? "")
  const role = roleName(thing.role)
  const name = label
    ? `“${label}” ${role}`
    : `${role.charAt(0).toUpperCase()}${role.slice(1)}`
  return isMaybeSmaller(pointed) ? `${name}, or something in it` : name
}

export function wordsOf(pointed: Pointed, phoneName: string): string {
  const { thing } = pointed
  const value = short(thing?.value ?? "")
  const { x, y } = thing && !isMaybeSmaller(pointed) ? middleOf(thing) : pointed.at
  return [
    `${thing ? nameOf(pointed) : "A place"}${isMaybeSmaller(pointed) ? "," : ""} on the ${phoneName} simulator`,
    ...(value ? [`It holds “${value}”`] : []),
    `At x ${x}, y ${y}, in ten-thousandths of the screen`,
  ].join("\n")
}
