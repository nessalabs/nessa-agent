import { expect, it } from "vitest"
import { liftOver, liftWithin, type Area } from "./lift"

const room = { ceiling: 8, gap: 8 }
const rest: Area = { left: 600, right: 1000, top: 700, bottom: 784 }
const area = (left: number, right: number, top: number, bottom: number): Area => ({
  left,
  right,
  top,
  bottom,
})

const overlaps = (one: Area, other: Area) =>
  one.left < other.right &&
  one.right > other.left &&
  one.top < other.bottom &&
  one.bottom > other.top

it.each<[string, readonly Area[], number]>([
  ["nothing to keep clear", [], 0],
  ["a composer under the cards", [area(200, 900, 730, 800)], 62],
  ["a composer beside the cards", [area(0, 600, 730, 800)], 0],
  ["a composer above the cards", [area(200, 900, 400, 600)], 0],
  [
    "a second composer where the cards would land",
    [area(200, 900, 730, 800), area(500, 1000, 600, 700)],
    192,
  ],
  ["no room above the composer", [area(200, 900, 60, 800)], 0],
])("[TOAST-006|test|stands-above-the-composer] lifts for %s", (_, places, lift) => {
  expect(liftOver(rest, places, room)).toBe(lift)
})

it("[TOAST-006|test|stands-above-the-composer] covers no place wherever the places are", () => {
  let seed = 7
  const next = (below: number) => {
    seed = (seed * 48_271) % 2_147_483_647
    return seed % below
  }
  let lifted = 0
  for (let round = 0; round < 5_000; round += 1) {
    const places = Array.from({ length: next(5) }, () => {
      const left = next(1000)
      const top = next(780)
      return area(left, left + 1 + next(600), top, top + 1 + next(200))
    })
    const lift = liftOver(rest, places, room)
    if (lift === 0) {
      const covered = places.filter((place) => overlaps(rest, place))
      const highest = Math.min(...places.map((place) => place.top))
      if (covered.length > 0)
        expect(highest - room.gap - (rest.bottom - rest.top)).toBeLessThan(room.ceiling)
      continue
    }
    lifted += 1
    const top = rest.top - lift
    const bottom = rest.bottom - lift
    expect(top).toBeGreaterThanOrEqual(room.ceiling)
    for (const place of places)
      expect(overlaps({ ...rest, top, bottom }, place)).toBe(false)
  }
  expect(lifted).toBeGreaterThan(500)
})

it("[TOAST-006|test|stands-above-the-composer] a fanned-out stack stays put, and comes down only to stay in the window", () => {
  expect(liftWithin(rest, 200, room)).toBe(200)
  expect(liftWithin({ ...rest, top: 150 }, 200, room)).toBe(142)
  expect(liftWithin({ ...rest, top: -20 }, 200, room)).toBe(0)
})
