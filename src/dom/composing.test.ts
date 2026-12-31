import { describe, expect, it } from "vitest"
import { composing } from "./composing"

describe("composing", () => {
  it("counts a press inside an input method's composition, by either signal", () => {
    expect(composing({ nativeEvent: { isComposing: true }, keyCode: 13 })).toBe(true)
    expect(composing({ nativeEvent: { isComposing: false }, keyCode: 229 })).toBe(true)
    expect(composing({ nativeEvent: { isComposing: false }, keyCode: 13 })).toBe(false)
  })
})
