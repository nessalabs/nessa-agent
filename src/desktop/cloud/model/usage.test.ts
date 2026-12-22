import { describe, expect, it } from "vitest"
import { meterFull, meterShare } from "./usage"

describe("a plan's meter", () => {
  it.each([
    [{ used: 5, most: 10 }, 0.5, false],
    [{ used: 10, most: 10 }, 1, true],
    [{ used: 12, most: 10 }, 1, true],
    [{ used: 0, most: 0 }, 1, true],
    [{ used: 900, most: null }, null, false],
  ])("[CLOUDUI-008|test|meter] %o", (meter, share, full) => {
    expect(meterShare(meter)).toBe(share)
    expect(meterFull(meter)).toBe(full)
  })
})
