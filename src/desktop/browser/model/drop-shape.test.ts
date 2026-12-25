import { expect, it } from "vitest"
import { dropLean, dropShape } from "./drop-shape"

const steps = (from: number, to: number, count: number) =>
  Array.from({ length: count + 1 }, (_, at) => from + ((to - from) * at) / count)

function edgeAt(depth: number, half: number, away: number): number {
  const at = (t: number) => {
    const u = 1 - t
    const y =
      u ** 3 * -half + 3 * u * u * t * (-half * 0.42) + 3 * u * t * t * (-half * 0.5)
    const x = u ** 3 * -2 + 3 * u * t * t * depth + t ** 3 * depth
    return { x, y }
  }
  let low = 0
  let high = 1
  for (let turn = 0; turn < 40; turn += 1) {
    const middle = (low + high) / 2
    if (at(middle).y < -away) low = middle
    else high = middle
  }
  return at(low).x
}

it("[PAGESWIPE-008|test] keeps the arrow inside the drop and on its centre at every depth", () => {
  let shown = 0
  for (const pull of steps(0, 1.2, 40))
    for (const full of steps(0, 1.1, 6))
      for (const open of steps(0, 1.06, 40)) {
        const { depth, half, arrow } = dropShape({ pull, full, open, middle: 200 })
        if (arrow.shown < 0.02) continue
        shown += 1
        expect(arrow.x * 2).toBeCloseTo(depth, 9)
        expect(arrow.x - arrow.width).toBeGreaterThan(1)
        expect(edgeAt(depth, half, arrow.height)).toBeGreaterThan(
          arrow.x + arrow.width + 1,
        )
      }
  expect(shown).toBeGreaterThan(500)
})

it("[PAGESWIPE-008|test] is gone at rest and once the list is open", () => {
  expect(dropShape({ pull: 0, full: 0, open: 0, middle: 200 }).depth).toBe(0)
  const open = dropShape({ pull: 1, full: 1, open: 1, middle: 200 })
  expect([open.depth, open.arrow.shown]).toEqual([0, 0])
  expect(dropShape({ pull: 1, full: 1, open: dropLean, middle: 200 }).depth).toBe(77)
})
