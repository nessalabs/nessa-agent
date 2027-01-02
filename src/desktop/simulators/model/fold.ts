import type { PhoneModel } from "./phones"

export const flat = 180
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
}

export function bentAt(degrees: number): Bent {
  return { yaw: -Math.min(flat - degrees, degrees) / 2, raise: flat - degrees }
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

export interface Part {
  readonly x: number
  readonly y: number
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

export const percentOpen = (degrees: number) => Math.round((degrees / flat) * 100)
