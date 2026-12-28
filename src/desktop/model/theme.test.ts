import { expect, it } from "vitest"
import { defaultDesktopTheme } from "./theme"

it("defaults to a neutral theme", () => {
  expect(defaultDesktopTheme).toBe("graphite")
})
