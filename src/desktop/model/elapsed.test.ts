import { expect, it } from "vitest"
import { elapsedText } from "./elapsed"

it("shows minutes and seconds, and never less than none", () => {
  expect(elapsedText(1_000, 66_000)).toBe("1:05")
  expect(elapsedText(5_000, 0)).toBe("0:00")
})
