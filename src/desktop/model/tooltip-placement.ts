export interface Box {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

export type TooltipSide = "below" | "above" | "right" | "left"

export interface TooltipPlacement {
  readonly x: number
  readonly y: number
  readonly side: TooltipSide
}

export function trafficLightsBox(zoom: number): Box {
  return { left: 0, top: 0, width: 84 / zoom, height: 24 + 12 / zoom }
}

export const tooltipSpacing = { gap: 6, margin: 8 } as const

const overlaps = (a: Box, b: Box) =>
  a.left < b.left + b.width &&
  b.left < a.left + a.width &&
  a.top < b.top + b.height &&
  b.top < a.top + a.height

export function placeTooltip(
  anchor: Box,
  tip: { readonly width: number; readonly height: number },
  window: { readonly width: number; readonly height: number },
  {
    prefer = "below",
    avoid,
    align = "centre",
    spacing = tooltipSpacing,
  }: {
    prefer?: TooltipSide
    avoid?: Box
    align?: "centre" | "end"
    spacing?: { readonly gap: number; readonly margin: number }
  } = {},
): TooltipPlacement {
  const { gap, margin } = spacing
  const across = prefer === "right" || prefer === "left"
  const clamp = (value: number, room: number, size: number) =>
    Math.max(margin, Math.min(value, room - margin - size))
  const x = across
    ? 0
    : clamp(
        align === "end"
          ? anchor.left + anchor.width - tip.width
          : anchor.left + anchor.width / 2 - tip.width / 2,
        window.width,
        tip.width,
      )
  const y = across
    ? clamp(anchor.top + anchor.height / 2 - tip.height / 2, window.height, tip.height)
    : 0
  const at = (side: TooltipSide) => {
    switch (side) {
      case "below":
        return { x, y: anchor.top + anchor.height + gap }
      case "above":
        return { x, y: anchor.top - gap - tip.height }
      case "right":
        return { x: anchor.left + anchor.width + gap, y }
      case "left":
        return { x: anchor.left - gap - tip.width, y }
    }
  }
  const usable = (side: TooltipSide) => {
    const spot = at(side)
    const inside =
      spot.x >= margin &&
      spot.x + tip.width <= window.width - margin &&
      spot.y >= margin &&
      spot.y + tip.height <= window.height - margin
    const box = { left: spot.x, top: spot.y, width: tip.width, height: tip.height }
    return inside && !(avoid && overlaps(box, avoid))
  }
  const opposite: Record<TooltipSide, TooltipSide> = {
    below: "above",
    above: "below",
    right: "left",
    left: "right",
  }
  const other = opposite[prefer]
  const side = usable(prefer) || !usable(other) ? prefer : other
  const spot = at(side)
  return { x: Math.round(spot.x), y: Math.round(spot.y), side }
}
