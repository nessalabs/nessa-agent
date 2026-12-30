export interface Area {
  readonly left: number
  readonly right: number
  readonly top: number
  readonly bottom: number
}

interface Room {
  readonly ceiling: number
  readonly gap: number
}

export function liftWithin(rest: Area, lift: number, { ceiling }: Room): number {
  return Math.max(0, Math.min(lift, rest.top - ceiling))
}

export function liftOver(
  rest: Area,
  places: readonly Area[],
  { ceiling, gap }: Room,
): number {
  const height = rest.bottom - rest.top
  let bottom = rest.bottom
  for (const place of [...places].sort((a, b) => b.bottom - a.bottom)) {
    if (place.left >= rest.right || place.right <= rest.left) continue
    if (place.top >= bottom || place.bottom <= bottom - height) continue
    bottom = place.top - gap
  }
  return bottom - height < ceiling ? 0 : rest.bottom - bottom
}
