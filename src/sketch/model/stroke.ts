export interface Spot {
  readonly x: number
  readonly y: number
}

export const MARKS = ["circle", "box", "underline", "arrow", "bracket"] as const

export const COLORS = [
  "ink",
  "gray",
  "white",
  "blue",
  "green",
  "yellow",
  "red",
  "brown",
] as const

export interface Mark {
  readonly kind: (typeof MARKS)[number]
  readonly from: Spot
  readonly to: Spot
  readonly label?: string
}

export interface Stroke extends Omit<Mark, "kind"> {
  readonly kind: Mark["kind"] | "line"
  readonly path?: readonly Spot[]
  readonly color?: (typeof COLORS)[number]
}

export function boxOf(spots: readonly Spot[]) {
  const across = spots.map(({ x }) => x)
  const down = spots.map(({ y }) => y)
  return {
    x: Math.min(...across),
    y: Math.min(...down),
    right: Math.max(...across),
    bottom: Math.max(...down),
  }
}
