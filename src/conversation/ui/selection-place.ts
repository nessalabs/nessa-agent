export interface SelectionPlace {
  readonly left: number
  readonly top: number
  readonly below: boolean
}

export interface SelectionPillSize {
  readonly roomAbove: number
  readonly halfWidth: number
}

export function selectionPlace(
  range: Pick<DOMRect, "top" | "bottom" | "left" | "width">,
  box: Pick<DOMRect, "top" | "left" | "width">,
  scrollTop: number,
  { roomAbove, halfWidth }: SelectionPillSize,
): SelectionPlace {
  const below = range.top - box.top < roomAbove
  const middle = range.left + range.width / 2 - box.left
  return {
    left: Math.min(
      Math.max(middle, halfWidth),
      Math.max(box.width - halfWidth, halfWidth),
    ),
    top: (below ? range.bottom : range.top) - box.top + scrollTop,
    below,
  }
}
