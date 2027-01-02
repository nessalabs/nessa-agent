import type { Spot } from "./asked"

export type Orientation =
  "portrait" | "portrait_upside_down" | "landscape_left" | "landscape_right"

export interface Screen {
  readonly width: number
  readonly height: number
  readonly orientation?: string
  readonly hingeDegrees?: number
  readonly duoViewOrientation?: string
}

export type Turn = 0 | 90 | 180 | 270

export interface Pose {
  readonly turn: Turn
  readonly orientation: Orientation
  readonly hinge?: number
}

export const turns: ReadonlyMap<string, Turn> = new Map<Orientation, Turn>([
  ["portrait", 0],
  ["landscape_left", 90],
  ["portrait_upside_down", 180],
  ["landscape_right", 270],
])
const coverShape = 1_398 / 2_034
const innerShape = 2_007 / 2_853
const innerTurn = 90

const heldAs = ({ orientation, hingeDegrees, duoViewOrientation }: Screen) =>
  (hingeDegrees === undefined ? orientation : duoViewOrientation) ?? "portrait"

const isInner = ({ width, height, hingeDegrees }: Screen) =>
  hingeDegrees !== undefined && width / height > (coverShape + innerShape) / 2

export function turnOf(screen: Screen): Turn {
  const held = turns.get(heldAs(screen)) ?? 0
  if (isInner(screen)) return ((held + innerTurn) % 360) as Turn
  return screen.width > screen.height && held !== 180 ? 0 : held
}

export function poseOf(screen: Screen): Pose | undefined {
  if (screen.width <= 0 || screen.height <= 0) return undefined
  const held = heldAs(screen)
  const { hingeDegrees: hinge } = screen
  return {
    turn: turnOf(screen),
    orientation: turns.has(held) ? (held as Orientation) : "portrait",
    ...(hinge === undefined ? {} : { hinge }),
  }
}

const homeBarFrom = 0.93
export const edges = { left: 1, top: 2, bottom: 3, right: 4 } as const

export function edgeOf(screen: Screen, { y }: Spot): number | undefined {
  if (y < homeBarFrom) return undefined
  const low = uprightSpot(screen, { x: 0.5, y: 1 })
  if (low.x === 0) return edges.left
  if (low.x === 1) return edges.right
  return low.y === 0 ? edges.top : edges.bottom
}

export const uprightSpot = (screen: Screen, spot: Spot): Spot =>
  turned(turnOf(screen), spot)

export const turnedBack = (turn: Turn, spot: Spot): Spot =>
  turned(((360 - turn) % 360) as Turn, spot)

export function turned(turn: Turn, { x, y }: Spot): Spot {
  switch (turn) {
    case 0:
      return { x, y }
    case 90:
      return { x: y, y: 1 - x }
    case 180:
      return { x: 1 - x, y: 1 - y }
    case 270:
      return { x: 1 - y, y: x }
  }
}
