import { expect, it } from "vitest"
import { shownSize, textSizes } from "./look"

it("[SIMVIEW-018|test|nearest] marks the size a phone has, and the next smaller one for a size that isn't offered", () => {
  for (const { size } of textSizes) expect(shownSize(size)).toBe(size)
  expect(shownSize("extra_small")).toBe("small")
  expect(shownSize("medium")).toBe("small")
  expect(shownSize("extra_large")).toBe("large")
  expect(shownSize("accessibility_extra_large")).toBe("accessibility_medium")
  expect(shownSize(undefined)).toBeUndefined()
})
