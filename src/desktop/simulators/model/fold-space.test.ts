import { expect, it } from "vitest"
import { isOn, isShut, type Side } from "./fold"
import {
  extentOf,
  foldSpace,
  isPartSeen,
  leafOf,
  parts,
  placeOnFold,
  round,
  thick,
} from "./fold-space"
import { moved, inOrder, sized, spotOf, spotUnder, swung } from "./matrix"

const leaf = leafOf({ width: 1_398, height: 2_034 })
const box = { width: 700, height: 600 }
const spaceAt = (degrees: number, roll = 0) => foldSpace({ box, leaf, degrees, roll })

const spots = [0.03, 0.3, 0.49, 0.71, 0.97].flatMap((x) =>
  [0.02, 0.5, 0.98].map((y) => ({ x, y })),
)
const down = (y: number) => y * (leaf.high - leaf.rim * 2) + leaf.rim - leaf.high / 2

function drawnAt(x: number, y: number, degrees: number, side: Side, roll: number) {
  const { left, right } = spaceAt(degrees, roll)
  if (side === "outside") {
    const across = -(x * (1 - leaf.rim * 2) + leaf.rim)
    return spotOf(left, across, down(y), -thick)
  }
  const across = x * (2 - leaf.rim * 2) - 1 + leaf.rim
  return spotOf(across < 0 ? left : right, across, down(y))
}

it("[SIMVIEW-014|test|touch-lands] finds the place under the pointer however far the phone is folded and whichever way it is held", () => {
  const bends = Array.from({ length: 181 }, (_, degrees) => ({
    degrees,
    side: isShut(degrees) ? ("outside" as const) : ("inside" as const),
  }))
  for (const roll of [0, 90, -90, 180])
    for (const { degrees, side } of bends)
      for (const { x, y } of spots) {
        const at = drawnAt(x, y, degrees, side, roll)
        const found = placeOnFold(at, spaceAt(degrees, roll), degrees, leaf, side)
        expect(found?.x).toBeCloseTo(x, 6)
        expect(found?.y).toBeCloseTo(y, 6)
      }
})

it("[SIMVIEW-014|test|touch-lands] takes no touch beside the phone, or on a screen that faces away", () => {
  const middle = { x: 0, y: 0 }
  expect(placeOnFold(middle, spaceAt(170), 170, leaf, "outside")).toBeUndefined()
  expect(placeOnFold(middle, spaceAt(75), 75, leaf, "outside")).toBeUndefined()
  expect(placeOnFold(middle, spaceAt(20), 20, leaf, "inside")).toBeUndefined()
  const beside = placeOnFold({ x: 349, y: 0 }, spaceAt(0), 0, leaf, "outside")
  expect(beside && isOn(beside)).toBe(false)
})

it("[SIMVIEW-014|test|own-shape] shows a screen only from its front", () => {
  const seen = (degrees: number) => parts.filter((part) => isPartSeen(degrees, part))
  for (const degrees of [0, 22, 59]) expect(seen(degrees)).toEqual(["right", "outside"])
  for (const degrees of [61, 130, 180]) expect(seen(degrees)).toEqual(["right", "left"])
})

it("[SIMVIEW-014|test|bends] keeps the whole phone in the middle of its box at every angle and while it turns", () => {
  const along = Array.from({ length: 7 }, (_, step) => (step / 12) * Math.PI)
  const edge = [
    { x: 0, y: leaf.high / 2 },
    ...along.map((angle) => ({
      x: 1 - round * (1 - Math.cos(angle)),
      y: leaf.high / 2 - round * (1 - Math.sin(angle)),
    })),
  ]
  for (const roll of [0, 15, 30, 45, 60, 75, 90])
    for (let degrees = 0; degrees <= 180; degrees += 4) {
      const { left, right } = spaceAt(degrees, roll)
      const corners = [-1, 1].flatMap((end) =>
        [0, -thick].flatMap((z) =>
          edge.flatMap(({ x, y }) => [
            spotOf(right, x, end * y, z),
            spotOf(left, -x, end * y, z),
          ]),
        ),
      )
      const most = Math.max(...corners.map(({ x, y }) => Math.hypot(x, y)))
      expect(most).toBeLessThan(Math.hypot(box.width, box.height) / 2)
      for (const { x, y } of corners) {
        expect(Math.abs(x)).toBeLessThanOrEqual(box.width / 2 + 0.01)
        expect(Math.abs(y)).toBeLessThanOrEqual(box.height / 2 + 0.01)
      }
    }
})

it("[SIMVIEW-014|test|own-shape] is a little wider than one half when closed, for its hinge, and two halves when open", () => {
  expect(extentOf(0, leaf).wide).toBeGreaterThan(1)
  expect(extentOf(0, leaf).wide).toBeLessThan(1.05)
  expect(extentOf(180, leaf).wide).toBeCloseTo(2, 5)
  for (let degrees = 0; degrees < 180; degrees += 1) {
    const step = extentOf(degrees + 1, leaf).wide - extentOf(degrees, leaf).wide
    expect(Math.abs(step)).toBeLessThan(0.05)
  }
})

it("[SIMVIEW-014|test|touch-lands] finds the spot a matrix drew somewhere, and none on a surface seen from its edge", () => {
  const leaning = inOrder(moved(3, 4), sized(20, 30), swung(40))
  const found = spotUnder(leaning, spotOf(leaning, 0.4, -0.2))
  expect(found?.x).toBeCloseTo(0.4, 9)
  expect(found?.y).toBeCloseTo(-0.2, 9)
  expect(spotUnder(swung(90), { x: 0.2, y: 0 })).toBeUndefined()
})
