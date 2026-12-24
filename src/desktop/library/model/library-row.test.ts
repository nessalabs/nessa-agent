import { describe, expect, it } from "vitest"
import { placeOf, whenOf } from "./library-row"

const minute = 60_000
const now = 1_000 * minute

describe("a Library row's time", () => {
  it("[LIBRARY-025|unit|recents-says-opened-or-published] says Opened when the open is its place and Updated otherwise", () => {
    const hourAgo = now - 60 * minute
    expect(whenOf({ recordedAtMs: hourAgo, recentAt: hourAgo }, "recent", now)).toBe(
      "Updated 1h ago",
    )
    const opened = { recordedAtMs: hourAgo, openedAt: now - 4 * minute }
    expect(whenOf({ ...opened, recentAt: now - 4 * minute }, "recent", now)).toBe(
      "Opened 4m ago",
    )
    expect(
      whenOf(
        {
          recordedAtMs: now - minute,
          openedAt: now - 90 * minute,
          recentAt: now - minute,
        },
        "recent",
        now,
      ),
    ).toBe("Updated 1m ago")
    expect(
      whenOf({ recordedAtMs: hourAgo - minute, recentAt: hourAgo }, "recent", now),
    ).toBe("Updated 1h ago")
    expect(whenOf(opened, "newest", now)).toBe("1h ago")
  })

  it("[LIBRARY-020|unit|merged-by-the-sorts-key] is placed by recentAt under recent and by recordedAt under newest", () => {
    const row = { recordedAtMs: 10, recentAt: 60 }
    expect(placeOf(row, "recent")).toBe(60)
    expect(placeOf(row, "newest")).toBe(10)
  })
})
