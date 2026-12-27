import type { Spot } from "./asked"

export interface Screen {
  readonly width: number
  readonly height: number
  readonly orientation?: string
  readonly hingeDegrees?: number
}

export interface Shown {
  readonly width: number
  readonly height: number
}

export function turnIsKnown(screen: Screen, shown: Shown): boolean {
  const { width, height, orientation, hingeDegrees } = screen
  if (hingeDegrees !== undefined) return true
  const sideways = width > height || (orientation ?? "").startsWith("landscape")
  return sideways === shown.width > shown.height
}

const homeBarFrom = 0.93
const edges = { left: 1, top: 2, bottom: 3, right: 4 } as const

export function edgeOf(screen: Screen, { y }: Spot): number | undefined {
  if (y < homeBarFrom) return undefined
  const low = uprightSpot(screen, { x: 0.5, y: 1 })
  if (low.x === 0) return edges.left
  if (low.x === 1) return edges.right
  return low.y === 0 ? edges.top : edges.bottom
}

export function uprightSpot(screen: Screen, { x, y }: Spot): Spot {
  const { width, height, orientation, hingeDegrees } = screen
  if (hingeDegrees !== undefined) return { x, y }
  if (orientation === "portrait_upside_down") return { x: 1 - x, y: 1 - y }
  if (width > height) return { x, y }
  if (orientation === "landscape_left") return { x: y, y: 1 - x }
  if (orientation === "landscape_right") return { x: 1 - y, y: x }
  return { x, y }
}
