import type { PhoneModel } from "./phones"

export const flat = 180
export const eyeAway = 12.6
export const foldMs = 520
const sameWithin = 2

export const poses = [
  { id: "closed", label: "Closed", degrees: 0, icon: "foldClosed" },
  { id: "book", label: "Book", degrees: 130, icon: "foldBook" },
  { id: "open", label: "Open", degrees: flat, icon: "foldOpen" },
] as const

export type Side = "outside" | "inside"

export interface Bent {
  readonly yaw: number
  readonly raise: number
  readonly shift: number
  readonly wide: number
}

const radians = (degrees: number) => (degrees * Math.PI) / 180

export function bentAt(degrees: number): Bent {
  const raise = flat - degrees
  const yaw = -Math.min(raise, degrees) / 2
  const ends = [-Math.cos(radians(raise + yaw)), 0, Math.cos(radians(yaw))]
  const [least, most] = [Math.min(...ends), Math.max(...ends)]
  return { yaw, raise, shift: -(least + most) / 2, wide: most - least }
}

export function isShut(degrees: number): boolean {
  const { yaw, raise } = bentAt(degrees)
  return raise + yaw > 90
}

const mostShut = 40
const leastSpread = 80

export function seenAt(degrees: number, side: Side): number {
  const isAtEnd = isPosed(degrees, 0) || isPosed(degrees, flat)
  if (isAtEnd || isShut(degrees) === (side === "outside")) return degrees
  return side === "outside" ? mostShut : leastSpread
}

const fadesBelow = 0.8
const longestFadeMs = 800

export const isFading = (shown: number, next: number, darkForMs: number): boolean =>
  next < shown * fadesBelow && darkForMs < longestFadeMs

export interface Leaf {
  readonly shape: number
  readonly rim: number
  readonly rimHigh: number
}

const rimOfWidth = 0.035

export function leafOf({ width, height }: Pick<PhoneModel, "width" | "height">): Leaf {
  const rim = width * rimOfWidth
  return {
    shape: (width + rim * 2) / (height + rim * 2),
    rim: rim / (width + rim * 2),
    rimHigh: rim / (height + rim * 2),
  }
}

export interface Part {
  readonly x: number
  readonly y: number
}

export function placeOnFold(
  at: Part,
  degrees: number,
  { shape, rim, rimHigh }: Leaf,
  side: Side,
): Part | undefined {
  const { yaw, raise, shift } = bentAt(degrees)
  const isCoverSeen = isShut(degrees)
  if (isCoverSeen !== (side === "outside")) return undefined
  const turned = radians(isCoverSeen || at.x < shift ? raise + yaw : yaw)
  const along = (at.x - shift) / (Math.cos(turned) - (at.x * Math.sin(turned)) / eyeAway)
  const y = at.y * shape * (1 + (along * Math.sin(turned)) / eyeAway) + 0.5
  const x =
    side === "outside"
      ? (-along - rim) / (1 - rim * 2)
      : (along + 1 - rim) / (2 - rim * 2)
  return { x, y: (y - rimHigh) / (1 - rimHigh * 2) }
}

export const uprightPart = ({ x, y }: Part, turn: number): Part => {
  switch (((turn % 360) + 360) % 360) {
    case 90:
      return { x: 1 - y, y: x }
    case 180:
      return { x: 1 - x, y: 1 - y }
    case 270:
      return { x: y, y: 1 - x }
    default:
      return { x, y }
  }
}

export const isOn = ({ x, y }: Part) => x >= 0 && x <= 1 && y >= 0 && y <= 1

export function sideOf(
  size: { readonly width: number; readonly height: number },
  model: Pick<PhoneModel, "width" | "height">,
): Side {
  const isLying = size.width > size.height
  const shape = isLying ? size.height / size.width : size.width / size.height
  return Math.abs(shape - model.width / model.height) < 0.008 ? "outside" : "inside"
}

const besideTurn = 90

export const frameTurn = (
  size: { readonly width: number; readonly height: number },
  model: PhoneModel | undefined,
): number => (model?.folds && sideOf(size, model) === "inside" ? besideTurn : 0)

export const isPosed = (degrees: number, pose: number) =>
  Math.abs(degrees - pose) <= sameWithin

export const isAsTold = (asked: number, told: number | undefined) =>
  told !== undefined && Math.round(asked) === Math.round(told)

export function foldingAt(from: number, to: number, milliseconds: number): number {
  const left = 1 - Math.min(1, Math.max(0, milliseconds / foldMs))
  return to + (from - to) * left ** 3
}

export const percentOpen = (degrees: number) => Math.round((degrees / flat) * 100)
