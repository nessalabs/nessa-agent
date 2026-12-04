import { describe, expect, it } from "vitest"
import { joinedPages } from "./timeline-pages"

describe("a timeline's pages", () => {
  it("keeps earlier pages across a fresh read of the newest page while it still holds their boundary", () => {
    const e = (entryId: string) => ({ entryId })
    const earlier = { entries: [e("a"), e("b")], boundary: "c" }
    expect(joinedPages(earlier, [e("c"), e("d")]).entries.map((x) => x.entryId)).toEqual([
      "a",
      "b",
      "c",
      "d",
    ])
    expect(joinedPages(earlier, [e("c"), e("d"), e("e")]).joined).toBe(true)
    expect(joinedPages(earlier, [e("x"), e("y")])).toEqual({
      joined: false,
      entries: [e("x"), e("y")],
    })
  })
})
