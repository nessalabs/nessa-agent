import { describe, expect, it } from "vitest"
import { emptyCopy, pageArrived, subscribed, subscribing } from "./issue-copy"
import { subIssues } from "./sub-issues"

const card = (issueId: string, number: number, status: string) => ({
  issueId,
  number,
  changeSeq: number,
  version: 1,
  status,
  parentId: "p",
  childCount: 0,
})

describe("sub-issue order", () => {
  it("puts a status the table does not own last, even one named like a prototype key", () => {
    let copy = subscribing(emptyCopy())
    const feed = copy.feed
    copy = subscribed(copy, {
      feed,
      head: { incarnation: "i", changeSeq: 3 },
      resumed: false,
    })
    copy = pageArrived(copy, {
      feed,
      issues: [card("a", 1, "constructor"), card("b", 2, "todo"), card("c", 3, "done")],
      complete: true,
    })
    expect(subIssues(copy, "p").rows.map((row) => row.card.issueId)).toEqual([
      "b",
      "c",
      "a",
    ])
  })
})
