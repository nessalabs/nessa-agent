import { describe, expect, it } from "vitest"
import { historyGroups } from "./history-groups"

const at = (text: string) => new Date(text).getTime()

describe("browser history days", () => {
  const now = at("2026-12-17T15:00:00")
  it("keeps one group per day, newest first, rows in their order", () => {
    const rows = [
      { id: "4", url: "https://d.test/", title: "D", at: at("2026-12-17T14:00:00") },
      { id: "3", url: "https://c.test/", title: "C", at: at("2026-12-17T09:00:00") },
      { id: "2", url: "https://b.test/", title: "B", at: at("2026-12-16T22:00:00") },
      { id: "1", url: "https://a.test/", title: "A", at: at("2026-12-17T08:00:00") },
    ]
    const groups = historyGroups(rows, now)
    expect(groups.map((group) => group.label)).toEqual(["Today", "Yesterday"])
    expect(groups[0].rows.map((row) => row.id)).toEqual(["4", "3", "1"])
  })
})
