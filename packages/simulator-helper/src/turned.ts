import type { Spot } from "./asked"

export interface Screen {
  readonly width: number
  readonly height: number
  readonly orientation?: string
  readonly hingeDegrees?: number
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
