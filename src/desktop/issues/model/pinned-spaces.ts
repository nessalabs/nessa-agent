export type PinnedSpaces = readonly string[]

export const noPinnedSpaces: PinnedSpaces = []

export function pinSpace(
  pins: PinnedSpaces,
  open: readonly string[],
  space: string,
  pinned: boolean,
): PinnedSpaces {
  const kept = pins.filter((each) => each !== space && open.includes(each))
  const next = pinned && open.includes(space) ? [...kept, space] : kept
  return next.length === pins.length && next.every((each, at) => each === pins[at])
    ? pins
    : next
}

export function pinnedFirst(
  spaces: readonly string[],
  pins: PinnedSpaces,
): readonly string[] {
  return spaces.some((each) => pins.includes(each))
    ? [
        ...spaces.filter((each) => pins.includes(each)),
        ...spaces.filter((each) => !pins.includes(each)),
      ]
    : spaces
}

export function dropBefore(
  rows: readonly string[],
  pins: PinnedSpaces,
  space: string,
  before: string | null,
): string | null {
  if (before === null || pins.includes(before) === pins.includes(space)) return before
  return pins.includes(space)
    ? null
    : (rows.find((each) => each !== space && !pins.includes(each)) ?? null)
}
