import { describe, expect, it } from "vitest"
import { nextPageMode, pageCloseAt, pageModeFor, pageOpenAt } from "./page-mode"

describe("nextPageMode", () => {
  it.each([
    ["card", false, pageOpenAt, true],
    ["card", false, pageOpenAt - 1, false],
    ["page", true, pageCloseAt, false],
    ["page", true, pageCloseAt + 1, true],
  ])("from the %s at %i lines", (_showing, showingPage, lines, next) => {
    expect(nextPageMode(showingPage, lines)).toBe(next)
  })

  it("holds either layout between the thresholds", () => {
    for (let lines = pageCloseAt + 1; lines < pageOpenAt; lines += 1) {
      expect(nextPageMode(false, lines)).toBe(false)
      expect(nextPageMode(true, lines)).toBe(true)
    }
  })
})

describe("pageModeFor", () => {
  it("measures only a draft long enough for its lines to matter, with the same answer", () => {
    for (const showingPage of [false, true]) {
      for (let length = 0; length <= pageOpenAt + 1; length += 1) {
        const draft = "\n".repeat(length)
        let measured = 0
        const next = pageModeFor(showingPage, draft, () => {
          measured += 1
          return length + 1
        })
        expect(next).toBe(nextPageMode(showingPage, length + 1))
        const settled = showingPage ? length < pageCloseAt : length < pageOpenAt - 1
        expect(measured).toBe(settled ? 0 : 1)
      }
    }
  })
})
