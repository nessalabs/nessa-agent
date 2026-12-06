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
    expect(
      refusalText({ code: "membership_managed_by_provider", change: "rename" }),
    ).toBe("People are managed at your identity provider.")
    expect(refusalText({ code: "invite_not_found", change: "rename" })).toBe(
      "That invite isn't waiting any more.",
    )
    expect(refusalText({ code: "person_standing_conflict", change: "rename" })).toBe(
      "That person changed just now. Try again.",
    )
    expect(refusalText({ code: "person_last_admin", change: "delete" })).toBe(
      "They’re the only admin. Make someone else an admin first.",
    )
    expect(refusalText({ code: "toString", change: "delete" })).toBe(
      "That didn't go through. Try again.",
    )
    expect(refusalText({ code: undefined, change: "delete" })).toBe(
      "That didn't go through. Try again.",
    )
  })
})
