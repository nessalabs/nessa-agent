export interface SelectionPlace {
  readonly left: number
  readonly top: number
  readonly below: boolean
  readonly lean: number
}

export interface SelectionPillSize {
  readonly roomAbove: number
  readonly halfWidth: number
}

const ARROW_ROOM = 20

export function selectionPlace(
  range: Pick<DOMRect, "top" | "bottom" | "left" | "width">,
  box: Pick<DOMRect, "top" | "left" | "width" | "height">,
  scrollTop: number,
  { roomAbove, halfWidth }: SelectionPillSize,
): SelectionPlace {
  const below = range.top - box.top < roomAbove
  const lowest = Math.max(box.height - roomAbove, 0)
  const middle = range.left + range.width / 2 - box.left
  const left = Math.min(
    Math.max(middle, halfWidth),
    Math.max(box.width - halfWidth, halfWidth),
  )
  const reach = Math.max(halfWidth - ARROW_ROOM, 0)
  return {
    left,
    top:
      (below ? Math.min(range.bottom - box.top, lowest) : range.top - box.top) +
      scrollTop,
    below,
    lean: Math.min(Math.max(middle - left, -reach), reach),
  }
}
