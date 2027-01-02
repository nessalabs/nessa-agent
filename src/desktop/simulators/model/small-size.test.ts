import { expect, it } from "vitest"
import type { Phone } from "./phones"
import { smallSize } from "./small-size"

const iphone: Phone = { phoneId: "17", name: "iPhone 17", system: "", power: "on" }
const model = { name: "iPhone Duo", width: 1_398, height: 2_034, folds: true }
const duo: Phone = { ...iphone, name: "iPhone Duo", model }

it("[SIMVIEW-019|test|own-shape] gives a small phone a box that fits it, on its side when it is held so", () => {
  const { width, height } = smallSize(iphone, 0, 0)
  expect(width).toBe(136)
  expect(height).toBeCloseTo(281.4, 1)
  expect(smallSize(iphone, -90, 0)).toMatchObject({ width: height, height: width })
  expect(smallSize(iphone, 180, 0)).toEqual(smallSize(iphone, 0, 0))
  expect(smallSize({ ...iphone, name: "iPad Pro 11-inch" }, 0, 0).width).toBe(184)
})

it("[SIMVIEW-019|test|own-shape] lies down with a picture that already lies on its side", () => {
  const standing = smallSize(iphone, 0, 0, { width: 1_206, height: 2_622 })
  const lying = smallSize(iphone, 0, 0, { width: 2_622, height: 1_206 })
  expect(lying.width).toBeCloseTo(standing.height, 5)
  expect(lying.across).toBe(lying.width)
  expect(Math.abs(lying.height - standing.width)).toBeLessThan(1)
  expect(lying.round).toBeCloseTo(standing.round, 5)
})

it("[SIMVIEW-019|test|own-shape] makes the box of a folding phone as wide as it is open", () => {
  const closed = smallSize(duo, 0, 0)
  const half = smallSize(duo, 0, 90)
  const open = smallSize(duo, 0, 180)
  expect(closed.width).toBeGreaterThan(closed.across)
  expect(closed.width).toBeLessThan(closed.across * 1.05)
  expect(half.width).toBeGreaterThan(closed.width)
  expect(half.width).toBeLessThan(open.width)
  expect(open.width).toBeCloseTo(2 * open.across)
  expect([closed.height, half.height]).toEqual([open.height, open.height])
})
