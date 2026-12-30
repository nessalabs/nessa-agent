export type Orientation =
  "portrait" | "landscape_left" | "portrait_upside_down" | "landscape_right"

export interface Held {
  readonly turn: number
  readonly orientation: Orientation
  readonly hinge?: number
}

export const heldUpright: Held = { turn: 0, orientation: "portrait" }

const round: readonly Orientation[] = [
  "portrait",
  "landscape_left",
  "portrait_upside_down",
  "landscape_right",
]

export const degreesOf = (orientation: Orientation) => round.indexOf(orientation) * 90

export const nextOrientation = (now: Orientation): Orientation =>
  round[(round.indexOf(now) + 1) % round.length] ?? "portrait"

export const nearestTurn = (last: number, turn: number) =>
  turn + 360 * Math.round((last - turn) / 360)

const isAngle = (value: unknown, most: number): value is number =>
  typeof value === "number" && value >= 0 && value <= most

export function heldFrom(told: string): Held | undefined {
  let read: unknown
  try {
    read = JSON.parse(told)
  } catch {
    return undefined
  }
  if (typeof read !== "object" || read === null) return undefined
  const { turn, orientation, hinge } = read as Partial<Record<keyof Held, unknown>>
  const known = round.find((each) => each === orientation)
  if (!isAngle(turn, 270) || !known) return undefined
  return { turn, orientation: known, ...(isAngle(hinge, 180) ? { hinge } : {}) }
}

export const isLying = (roll: number) => Math.abs(roll) % 180 === 90
