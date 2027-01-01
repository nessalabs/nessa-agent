import { expect, it } from "vitest"
import {
  bentAt,
  frameTurn,
  isAsTold,
  isShut,
  percentOpen,
  seenAt,
  sideOf,
  uprightPart,
} from "./fold"

const duo = { name: "iPhone Duo", width: 1_398, height: 2_034, folds: true }

it("[SIMVIEW-014|test|own-shape] tells the two screens apart by their shape, and turns the inner one upright", () => {
  expect(sideOf({ width: 1_398, height: 2_034 }, duo)).toBe("outside")
  expect(sideOf({ width: 2_007, height: 2_853 }, duo)).toBe("inside")
  expect(sideOf({ width: 2_853, height: 2_007 }, duo)).toBe("inside")
  expect(frameTurn({ width: 2_007, height: 2_853 }, duo)).toBe(90)
  expect(frameTurn({ width: 1_398, height: 2_034 }, duo)).toBe(0)
  expect(frameTurn({ width: 1_206, height: 2_622 }, undefined)).toBe(0)
})

it("[SIMVIEW-014|test|bends] turns both halves to the person as far as it bends", () => {
  expect(bentAt(0).raise).toBe(180)
  expect(bentAt(0).yaw).toBeCloseTo(0)
  expect(bentAt(90)).toEqual({ yaw: -45, raise: 90 })
  expect(bentAt(180).yaw).toBeCloseTo(0)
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

it("[SIMVIEW-014|test|slides] says how far it is open, and knows when the phone is where it was asked to be", () => {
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
