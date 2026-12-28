import { expect, it } from "vitest"
import { backoffMs } from "./backoff"

const limits = { firstMs: 100, longestMs: 1_000 }

it("doubles up to the longest pause", () => {
  expect([0, 1, 2, 3, 4, 1_000_000].map((nth) => backoffMs(limits, nth, 1))).toEqual([
    100, 200, 400, 800, 1_000, 1_000,
  ])
})

it("takes off up to half by chance", () => {
  expect(backoffMs(limits, 1, 0)).toBe(100)
  expect(backoffMs(limits, 1, 0.5)).toBe(150)
})
