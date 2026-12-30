export interface TrailPlace {
  readonly key: string
}

export type PlaceStanding = "here" | "away" | "gone"

export type TrailDirection = "back" | "forward"

export interface WindowTrail<Place extends TrailPlace> {
  readonly steps: readonly Place[]
  readonly at: number
  readonly from: number | null
}

export type TrailEvent<Place extends TrailPlace> =
  | { readonly type: "went"; readonly to: number }
  | {
      readonly type: "settled"
      readonly place: Place | null
      readonly beside: boolean
    }

export const trailLimit = 100

export const emptyTrail: WindowTrail<never> = { steps: [], at: -1, from: null }

export function reach<Place extends TrailPlace>(
  { steps, at }: WindowTrail<Place>,
  direction: TrailDirection,
  standing: (place: Place) => PlaceStanding,
): number | null {
  const step = direction === "back" ? -1 : 1
  for (let index = at + step; index >= 0 && index < steps.length; index += step)
    if (standing(steps[index]) === "away") return index
  return null
}

export function nextTrail<Place extends TrailPlace>(
  trail: WindowTrail<Place>,
  event: TrailEvent<Place>,
  limit: number = trailLimit,
): WindowTrail<Place> {
  if (event.type === "went")
    return event.to === trail.at || trail.steps[event.to] === undefined
      ? trail
      : { ...trail, at: event.to, from: trail.from ?? trail.at }
  const { place, beside } = event
  if (trail.from !== null) return landed(trail, trail.from, place)
  if (place === null || trail.steps[trail.at]?.key === place.key) return trail
  if (beside && trail.at >= 0) return settledAt(replaced(trail, place), trail.at)
  const steps = [...trail.steps.slice(0, trail.at + 1), place].slice(-limit)
  return { steps, at: steps.length - 1, from: null }
}

function landed<Place extends TrailPlace>(
  trail: WindowTrail<Place>,
  from: number,
  place: Place | null,
): WindowTrail<Place> {
  if (place === null || trail.steps[trail.at]?.key === place.key)
    return { ...trail, from: null }
  if (trail.steps[from]?.key !== place.key)
    return settledAt(replaced(trail, place), trail.at)
  return settledAt(
    trail.steps.filter((_, index) => index !== trail.at),
    from > trail.at ? from - 1 : from,
  )
}

function replaced<Place extends TrailPlace>(
  { steps, at }: WindowTrail<Place>,
  place: Place,
): readonly Place[] {
  return steps.map((step, index) => (index === at ? place : step))
}

function settledAt<Place extends TrailPlace>(
  steps: readonly Place[],
  at: number,
): WindowTrail<Place> {
  const repeats = (index: number) =>
    index > 0 && steps[index].key === steps[index - 1].key
  return {
    steps: steps.filter((_, index) => !repeats(index)),
    at: at - steps.slice(0, at + 1).filter((_, index) => repeats(index)).length,
    from: null,
  }
}
