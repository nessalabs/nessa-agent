import { describe, expect, it } from "vitest"
import { colorSchemeInEffect, parseColorSchemeChoice } from "./color-scheme"

describe("the window's light or dark", () => {
  it("keeps each known choice and falls back to dark", () => {
    expect(["system", "light", "dark"].map(parseColorSchemeChoice)).toEqual([
      "system",
      "light",
      "dark",
    ])
    expect([null, undefined, "sepia", 3].map(parseColorSchemeChoice)).toEqual([
      "dark",
      "dark",
      "dark",
      "dark",
    ])
  })

  it("asks the system only when the choice is to match it", () => {
    expect(colorSchemeInEffect("system", true)).toBe("dark")
    expect(colorSchemeInEffect("system", false)).toBe("light")
    for (const systemIsDark of [true, false]) {
      expect(colorSchemeInEffect("light", systemIsDark)).toBe("light")
      expect(colorSchemeInEffect("dark", systemIsDark)).toBe("dark")
    }
  })
})
