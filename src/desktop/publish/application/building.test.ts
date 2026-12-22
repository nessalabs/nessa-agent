import { describe, expect, it } from "vitest"
import type { PageClash } from "../model/clash"
import type { PublishedPage } from "../model/page"
import { readBuilding } from "./building"

const clash: PageClash = {
  change: 1,
  theirs: { personId: "maya", by: "Maya", at: 1 },
  yours: { personId: "you", at: 2 },
  merge: { kind: "not_started" },
}

describe("reading a page to build on", () => {
  it("[BUILDUI-001|test|page-read-first] a publish between the reads leaves the older change number with the newer clash", async () => {
    let live = 1
    const after = <T>(value: T) => {
      live += 1
      return Promise.resolve(value)
    }
    const { page, clash: found } = await readBuilding(
      {
        page: () => after({ change: live } as PublishedPage),
        clash: () => after(live > 1 ? clash : null),
      },
      "page",
    )
    expect(page.change).toBe(1)
    expect(found).toEqual(clash)
  })
})
