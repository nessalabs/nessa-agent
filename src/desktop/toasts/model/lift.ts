export interface Area {
  readonly left: number
  readonly right: number
  readonly top: number
  readonly bottom: number
}

export function liftOver(
  rest: Area,
  places: readonly Area[],
  { ceiling, gap }: { readonly ceiling: number; readonly gap: number },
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
