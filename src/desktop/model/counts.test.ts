import { describe, expect, it } from "vitest"
import { countLabel, plural } from "./counts"

describe("counts", () => {
  it("says a small count in full and a large one briefly", () => {
    expect(countLabel(0)).toBe("0")
    expect(countLabel(840)).toBe("840")
    expect(countLabel(1300)).toBe("1.3K")
  })

  it("pluralises one and many", () => {
    expect(plural(1, "agent")).toBe("1 agent")
    expect(plural(2, "agent")).toBe("2 agents")
    expect(plural(1, "child", "children")).toBe("1 child")
    expect(plural(3, "child", "children")).toBe("3 children")
  })
})
