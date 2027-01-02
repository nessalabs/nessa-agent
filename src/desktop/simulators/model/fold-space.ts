import { bentAt, isShut, type Part, type Side } from "./fold"
import {
  inOrder,
  moved,
  rolled,
  seenFrom,
  sized,
  spotOf,
  spotUnder,
  swung,
  type Matrix,
  type Spot,
} from "./matrix"
import type { PhoneModel } from "./phones"

export const eyeAway = 12.6
export const thick = 0.062
export const round = 0.15
export const innerRound = 0.018

export const spineOut = 0.028
const rimOfWidth = 0.035
const mostTall = 860
const spineSteps = 6

export interface Leaf {
  readonly high: number
  readonly rim: number
}

export function leafOf({ width, height }: Pick<PhoneModel, "width" | "height">): Leaf {
  const wide = width * (1 + rimOfWidth * 2)
  const rim = width * rimOfWidth
  return { high: (height + rim * 2) / wide, rim: rim / wide }
}

export interface Extent {
  readonly wide: number
  readonly tall: number
}

export function spineAt(raise: number, along: number, wide = 1) {
  const half = (raise / 360) * Math.PI
  const [s, c] = [Math.sin(half), Math.cos(half)]
  const turn = along * Math.PI
  const across = -Math.cos(turn) * thick * s
  const out = thick * c + Math.sin(turn) * spineOut * s * wide
  const [lean, rise] = [-Math.cos(turn) * spineOut, Math.sin(turn) * thick]
  const long = Math.hypot(lean, rise) || 1
  return {
    x: across * -c - out * s,
    z: across * s - out * c,
    outX: (lean * -c - rise * s) / long,
    outZ: (lean * s - rise * c) / long,
  }
}

interface Posed extends Extent {
  readonly right: Matrix
  readonly left: Matrix
}

function posed(degrees: number, { high }: Leaf): Posed {
  const { yaw, raise } = bentAt(degrees)
  const turnedRight = swung(yaw)
  const turnedLeft = swung(raise + yaw)
  const edges = [
    ...[0, -thick].flatMap((z) => [
      { of: turnedRight, x: 1, z },
      { of: turnedLeft, x: -1, z },
    ]),
    ...Array.from({ length: spineSteps + 1 }, (_, step) => ({
      of: turnedRight,
      ...spineAt(raise, step / spineSteps),
    })),
  ]
  const middleOf = (view: Matrix) => {
    const all = edges.map(({ of, x, z }) => spotOf(inOrder(view, of), x, high / 2, z))
    const across = all.map((spot) => spot.x)
    const [least, most] = [Math.min(...across), Math.max(...across)]
    return {
      middle: (least + most) / 2,
      wide: most - least,
      tall: 2 * Math.max(...all.map((spot) => spot.y)),
    }
  }
  const aside = moved(-middleOf(sized(1)).middle, 0)
  const view = inOrder(seenFrom(eyeAway), aside)
  const { middle, wide, tall } = middleOf(view)
  const centred = inOrder(moved(-middle, 0), view)
  return {
    wide,
    tall,
    right: inOrder(centred, turnedRight),
    left: inOrder(centred, turnedLeft),
  }
}

export const extentOf = (degrees: number, leaf: Leaf): Extent => {
  const { wide, tall } = posed(degrees, leaf)
  return { wide, tall }
}

export interface Box {
  readonly width: number
  readonly height: number
}

const turnedIn = ({ wide, tall }: Extent, roll: number, corner: number): Extent => {
  const [along, across] = [Math.abs(Math.cos(roll)), Math.abs(Math.sin(roll))]
  const [flatWide, flatTall] = [wide - corner * 2, tall - corner * 2]
  return {
    wide: flatWide * along + flatTall * across + corner * 2,
    tall: flatWide * across + flatTall * along + corner * 2,
  }
}

const fitted = ({ width, height }: Box, { wide, tall }: Extent) =>
  Math.min(width / wide, Math.min(height, mostTall) / tall)

export interface FoldSpace {
  readonly dots: number
  readonly right: Matrix
  readonly left: Matrix
  readonly turnedRight: number
  readonly turnedLeft: number
  readonly roll: number
}

export function foldSpace({
  box,
  leaf,
  degrees,
  roll,
  dots,
}: {
  box: Box
  leaf: Leaf
  degrees: number
  roll: number
  dots?: number
}): FoldSpace {
  const { right, left, ...extent } = posed(degrees, leaf)
  const turn = (roll / 180) * Math.PI
  const lying = Math.sin(turn) ** 2
  const turned = turnedIn(extent, turn, round * Math.max(0, degrees / 90 - 1))
  const across =
    dots ??
    Math.min(
      fitted(box, extent) * (1 - lying) +
        fitted({ width: box.height, height: box.width }, extent) * lying,
      box.width / turned.wide,
      box.height / turned.tall,
    )
  const shown = inOrder(rolled(roll), sized(across, across, across))
  const { yaw, raise } = bentAt(degrees)
  return {
    dots: across,
    right: inOrder(shown, right),
    left: inOrder(shown, left),
    turnedRight: yaw,
    turnedLeft: yaw + raise,
    roll,
  }
}

export const parts = ["right", "left", "outside"] as const
export type FacePart = (typeof parts)[number]

export const partIsOf = (part: FacePart): Side =>
  part === "outside" ? "outside" : "inside"

const turnedOver = inOrder(moved(0, 0, -thick), sized(-1, 1))

export const faceOf = (space: FoldSpace, part: FacePart): Matrix => {
  if (part === "right") return space.right
  return part === "left" ? space.left : inOrder(space.left, turnedOver)
}

export const isPartSeen = (degrees: number, part: FacePart) =>
  part === "right" || isShut(degrees) === (part === "outside")

export function faceBox(space: FoldSpace, { high }: Leaf, part: FacePart): Matrix {
  const from = part === "left" ? -1 : 0
  return inOrder(faceOf(space, part), moved(from, -high / 2), sized(1 / space.dots))
}

export function placeOnFold(
  at: Spot,
  space: FoldSpace,
  degrees: number,
  { high, rim }: Leaf,
  side: Side,
): Part | undefined {
  if (isShut(degrees) !== (side === "outside")) return undefined
  const down = (y: number) => (y + high / 2 - rim) / (high - rim * 2)
  if (side === "outside") {
    const found = spotUnder(faceOf(space, "outside"), at)
    return found && { x: (found.x - rim) / (1 - rim * 2), y: down(found.y) }
  }
  const onLeft = spotUnder(space.left, at)
  const found = onLeft && onLeft.x < 0 ? onLeft : spotUnder(space.right, at)
  return found && { x: (found.x + 1 - rim) / (2 - rim * 2), y: down(found.y) }
}
