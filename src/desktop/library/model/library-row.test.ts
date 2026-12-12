import { describe, expect, it } from "vitest"
import { placeOf, whenOf } from "./library-row"

const minute = 60_000
const now = 1_000 * minute

describe("a Library row's time", () => {
  it("[LIBRARY-025|unit|recents-says-opened-or-published] says Opened when the open is its place and Published otherwise", () => {
    const published = { recordedAt: now - 60 * minute }
    expect(whenOf(published, "recent", now)).toBe("Published 1h ago")
    expect(whenOf({ ...published, openedAt: now - 4 * minute }, "recent", now)).toBe(
      "Opened 4m ago",
    )
    expect(
      whenOf({ recordedAt: now - minute, openedAt: now - 90 * minute }, "recent", now),
    ).toBe("Published 1m ago")
    expect(whenOf({ ...published, openedAt: now - 4 * minute }, "newest", now)).toBe(
      "1h ago",
    )
  })

  it("[LIBRARY-020|unit|merged-by-the-sorts-key] is placed by recentAt under recent and by recordedAt under newest", () => {
    const row = { recordedAt: 10, recentAt: 60 }
    expect(placeOf(row, "recent")).toBe(60)
    expect(placeOf(row, "newest")).toBe(10)
    expect(placeOf({ recordedAt: 10 }, "recent")).toBe(10)
  })
})
