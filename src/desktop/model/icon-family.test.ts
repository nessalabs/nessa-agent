import { expect, it } from "vitest"
import { defaultIconFamily } from "./icon-family"

it("defaults to Nessa's own drawings", () => {
  expect(defaultIconFamily).toBe("nessa")
})
