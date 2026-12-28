import { describe, expect, it } from "vitest"
import { meterFull } from "./usage"

describe("a plan's meter", () => {
  it.each([
    [{ used: 5, most: 10 }, false],
    [{ used: 10, most: 10 }, true],
    [{ used: 12, most: 10 }, true],
    [{ used: 0, most: 0 }, true],
    [{ used: 900, most: null }, false],
  ])("[CLOUDUI-008|test|meter] %o", (meter, full) => {
    expect(meterFull(meter)).toBe(full)
  })
})
