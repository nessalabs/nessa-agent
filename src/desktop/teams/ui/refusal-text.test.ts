import { describe, expect, it } from "vitest"
import { refusalText } from "./refusal-text"

describe("refusalText", () => {
  it("blames the name only when a rename was refused as invalid", () => {
    expect(refusalText({ code: "invalid_request", change: "rename" })).toBe(
      "That name can't be used.",
    )
    expect(refusalText({ code: "invalid_request", change: "move" })).toBe(
      "That didn't go through. Try again.",
    )
  })

  it("explains known codes and falls back for anything else", () => {
    expect(refusalText({ code: "group_owns_resources", change: "delete" })).toBe(
      "It still owns work.",
    )
    expect(refusalText({ code: "toString", change: "delete" })).toBe(
      "That didn't go through. Try again.",
    )
    expect(refusalText({ code: undefined, change: "delete" })).toBe(
      "That didn't go through. Try again.",
    )
  })
})
