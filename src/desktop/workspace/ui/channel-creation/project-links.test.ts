import { describe, expect, it } from "vitest"
import { linkOf, withLink } from "./project-links"

describe("project links", () => {
  it("keeps a whole web address and refuses what is not one", () => {
    expect(linkOf("https://github.com/nessalabs/nessa-agent/tree/main?x=1")).toBe(
      "https://github.com/nessalabs/nessa-agent/tree/main?x=1",
    )
    expect(linkOf("example.com/docs")).toBe("https://example.com/docs")
    expect(linkOf("not a link")).toBeNull()
    expect(linkOf("javascript:alert(1)")).toBeNull()
    expect(linkOf("localhost")).toBeNull()
  })

  it("adds each link once under one Links heading after the instructions", () => {
    const once = withLink("Ship it.", "https://a.dev")
    expect(once).toBe("Ship it.\n\nLinks:\n- https://a.dev")
    const twice = withLink(once ?? "", "https://b.dev")
    expect(twice).toBe("Ship it.\n\nLinks:\n- https://a.dev\n- https://b.dev")
    expect(withLink(twice ?? "", "https://a.dev")).toBe(twice)
    expect(withLink("", "https://a.dev")).toBe("Links:\n- https://a.dev")
    expect(withLink("x", "nope nope")).toBeNull()
  })
})
