import { expect, it } from "vitest"
import { parseSwipeRest, restMs } from "./swipe-rest"

it("[PAGESWIPE-005|test] rests two seconds unless another time was chosen", () => {
  for (const stored of [null, "", "9s", 3, "constructor"])
    expect(restMs(parseSwipeRest(stored))).toBe(2_000)
  expect(restMs(parseSwipeRest("5s"))).toBe(5_000)
  expect(restMs(parseSwipeRest("click"))).toBeNull()
})
