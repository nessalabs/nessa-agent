import { describe, expect, it } from "vitest"
import { offers, type Viewer } from "./viewer"

const viewers: readonly Viewer[] = ["owner", "use", "comment", "read"]
const rank = (viewer: Viewer) => viewers.length - viewers.indexOf(viewer)

describe("what the one view offers each viewer", () => {
  for (const work of ["conversation", "issue"] as const)
    for (const viewer of viewers)
      it(`${work} viewed by ${viewer}`, () => {
        const given = offers(work, viewer)
        expect(given.own).toBe(viewer === "owner")
        if (work === "conversation") {
          expect(given.send).toBe(viewer === "owner" || viewer === "use")
          expect(given.comment).toBe(viewer === "comment")
        } else {
          expect(given.send).toBe(false)
          expect(given.comment).toBe(viewer !== "read")
        }
      })

  it("never offers a viewer more than one who ranks above them", () => {
    for (const work of ["conversation", "issue"] as const)
      for (const lower of viewers)
        for (const higher of viewers) {
          if (rank(higher) <= rank(lower)) continue
          const low = offers(work, lower)
          const high = offers(work, higher)
          expect(low.own && !high.own).toBe(false)
          expect(low.send && !high.send).toBe(false)
          expect((low.comment || low.send) && !(high.comment || high.send)).toBe(false)
        }
  })
  it("offers nothing once the share ended", () => {
    for (const work of ["conversation", "issue"] as const)
      expect(offers(work, "ended")).toEqual({ comment: false, send: false, own: false })
  })
})
