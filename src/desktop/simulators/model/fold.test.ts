import { expect, it } from "vitest"
import {
  bentAt,
  eyeAway,
  foldingAt,
  foldMs,
  frameTurn,
  isAsTold,
  isShut,
  leafOf,
  percentOpen,
  placeOnFold,
  seenAt,
  sideOf,
  uprightPart,
  type Part,
  type Side,
} from "./fold"

const duo = { name: "iPhone Duo", width: 1_398, height: 2_034, folds: true }
const leaf = leafOf(duo)

function drawnAt({ x, y }: Part, degrees: number, side: Side): Part {
  const { yaw, raise, shift } = bentAt(degrees)
  const along =
    side === "outside"
      ? -(x * (1 - leaf.rim * 2) + leaf.rim)
      : x * (2 - leaf.rim * 2) - 1 + leaf.rim
  const turned = ((along < 0 ? raise + yaw : yaw) * Math.PI) / 180
  const nearer = 1 + (along * Math.sin(turned)) / eyeAway
  const high = (y * (1 - leaf.rimHigh * 2) + leaf.rimHigh - 0.5) / leaf.shape
  return { x: (shift + along * Math.cos(turned)) / nearer, y: high / nearer }
}

const spots = [0.03, 0.3, 0.5, 0.71, 0.97].flatMap((x) =>
  [0.02, 0.5, 0.98].map((y) => ({ x, y })),
)

it("[SIMVIEW-014|test|touch-lands] finds the place under the pointer however far the phone is folded", () => {
  const bends = [
    ...[0, 18, 32, 50, 58].map((degrees) => ({ degrees, side: "outside" as const })),
    ...[62, 95, 120, 130, 155, 180].map((degrees) => ({
      degrees,
      side: "inside" as const,
    })),
  ]
  for (const { degrees, side } of bends)
    for (const spot of spots) {
      const found = placeOnFold(drawnAt(spot, degrees, side), degrees, leaf, side)
      expect(found?.x).toBeCloseTo(spot.x, 6)
      expect(found?.y).toBeCloseTo(spot.y, 6)
    }
})

it("[SIMVIEW-014|test|touch-lands] takes no touch on a screen that faces away or is covered", () => {
  expect(placeOnFold({ x: 0, y: 0 }, 170, leaf, "outside")).toBeUndefined()
  expect(placeOnFold({ x: 0, y: 0 }, 75, leaf, "outside")).toBeUndefined()
  expect(placeOnFold({ x: -0.4, y: 0 }, 20, leaf, "inside")).toBeUndefined()
})

it("[SIMVIEW-014|test|own-shape] tells the two screens apart by their shape, and turns the inner one upright", () => {
  expect(sideOf({ width: 1_398, height: 2_034 }, duo)).toBe("outside")
  expect(sideOf({ width: 2_007, height: 2_853 }, duo)).toBe("inside")
  expect(sideOf({ width: 2_853, height: 2_007 }, duo)).toBe("inside")
  expect(frameTurn({ width: 2_007, height: 2_853 }, duo)).toBe(90)
  expect(frameTurn({ width: 1_398, height: 2_034 }, duo)).toBe(0)
  expect(frameTurn({ width: 1_206, height: 2_622 }, undefined)).toBe(0)
})

it("[SIMVIEW-014|test|bends] keeps the phone in the middle, one leaf wide when closed and two when open", () => {
  expect(bentAt(0)).toMatchObject({ raise: 180, shift: -0.5, wide: 1 })
  expect(bentAt(180).wide).toBeCloseTo(2)
  expect(bentAt(180).shift).toBeCloseTo(0)
  for (let degrees = 0; degrees <= 180; degrees += 5)
    expect(bentAt(degrees).wide).toBeGreaterThan(0.86)
})

it("[SIMVIEW-014|test|bends] is shut as long as its outer screen is the one that is seen", () => {
  expect([0, 32, 59].map(isShut)).toEqual([true, true, true])
  expect([61, 90, 180].map(isShut)).toEqual([false, false, false])
})

it("[SIMVIEW-014|test|lit-side] draws the lit screen where it is seen, and bends as told wherever that shows it", () => {
  for (const side of ["outside", "inside"] as const)
    expect([0, 1, 179, 180].map((degrees) => seenAt(degrees, side))).toEqual([
      0, 1, 179, 180,
    ])
  for (let degrees = 3; degrees <= 177; degrees += 1) {
    expect(isShut(seenAt(degrees, "outside"))).toBe(true)
    expect(isShut(seenAt(degrees, "inside"))).toBe(false)
    expect(seenAt(degrees, isShut(degrees) ? "outside" : "inside")).toBe(degrees)
  }
})

it("[SIMVIEW-014|test|bends] goes from one pose to another and ends on it", () => {
  expect(foldingAt(0, 180, 0)).toBe(0)
  expect(foldingAt(0, 180, foldMs / 2)).toBeGreaterThan(90)
  expect(foldingAt(0, 180, foldMs)).toBe(180)
  expect(foldingAt(180, 0, foldMs * 2)).toBe(0)
  expect([0, 32, 180].map(percentOpen)).toEqual([0, 18, 100])
  expect(isAsTold(130, 130.2)).toBe(true)
  expect(isAsTold(130, 131)).toBe(false)
  expect(isAsTold(130, undefined)).toBe(false)
})

it("[SIMVIEW-015|test|touch-turned] says a touch as the person sees the phone, whichever way it is held", () => {
  const spot = { x: 0.2, y: 0.1 }
  expect(uprightPart(spot, 0)).toEqual(spot)
  expect(uprightPart(spot, 90)).toEqual({ x: 0.9, y: 0.2 })
  expect(uprightPart(spot, 180)).toEqual({ x: 0.8, y: 0.9 })
  expect(uprightPart(spot, -90)).toEqual(uprightPart(spot, 270))
})
