import { expect, it } from "vitest"
import { dims, folds, glidingAt, isJump, slides, turns } from "./glide"

it("[SIMVIEW-014|test|glides] goes from one angle to another without a jump and ends on it", () => {
  for (const glide of [folds, slides, turns, dims]) {
    expect(glidingAt(glide, 20, 180, -5)).toBe(20)
    expect(glidingAt(glide, 20, 180, glide.ms)).toBe(180)
    expect(glidingAt(glide, 180, 0, glide.ms * 2)).toBe(0)
    let last = 20
    for (let ms = 0; ms <= glide.ms; ms += glide.ms / 40) {
      const now = glidingAt(glide, 20, 180, ms)
      expect(now).toBeGreaterThanOrEqual(last)
      expect(now - last).toBeLessThan(32)
      last = now
    }
  }
})

it("[SIMVIEW-014|test|glides] takes a small step at once, so the phone stays under the hand", () => {
  expect(isJump(folds, 90, 96)).toBe(false)
  expect(isJump(folds, 180, 20)).toBe(true)
  expect(isJump(dims, 0, 1)).toBe(true)
})
