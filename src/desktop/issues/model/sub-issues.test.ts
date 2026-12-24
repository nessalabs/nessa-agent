import { describe, expect, it } from "vitest"
import { emptyCopy, following, startArrived } from "./issue-copy"
import { subIssues } from "./sub-issues"

const card = (issueId: string, number: number, status: string) => ({
  issueId,
  number,
  changeSeq: number,
  revision: 1,
  status,
  parentId: "p",
  childCount: 0,
})

describe("sub-issue order", () => {
  it("puts a status the table does not own last, even one named like a prototype key", () => {
    const empty = following(emptyCopy())
    const copy = startArrived(empty, {
      feed: empty.feed,
      issues: [card("a", 1, "constructor"), card("b", 2, "todo"), card("c", 3, "done")],
    })
    expect(subIssues(copy, "p").rows.map((row) => row.card.issueId)).toEqual([
      "b",
      "c",
      "a",
    ])
  })
})
