import { describe, expect, it } from "vitest"
import { takesExpansion } from "./composer-expansion"

describe("takesExpansion", () => {
  it("never closes the pane on a submit alone", () => {
    expect(takesExpansion(false, true)).toBe(false)
  })

  it("closes the pane for every reason a person or the composer gives", () => {
    expect(takesExpansion(false, false)).toBe(true)
  })

  it("opens the pane whatever the reason", () => {
    expect(takesExpansion(true, true)).toBe(true)
    expect(takesExpansion(true, false)).toBe(true)
  })
})
