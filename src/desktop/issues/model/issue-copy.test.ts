/** One case per rule of the desktop contract's section 3, in its order. */
import { describe, expect, it } from "vitest"
import {
  canMove,
  detailNeedsRead,
  detailOpened,
  detailRead,
  detailReadFailed,
  detailReadSent,
  emptyCopy,
  feedDown,
  feedRefused,
  frameArrived,
  frameFit,
  moveSent,
  moveSettled,
  pageArrived,
  shownStatus,
  subscribed,
  subscribing,
  type FeedCursor,
  type ProjectCopy,
} from "./issue-copy"

interface Card {
  issueId: string
  changeSeq: number
  version: number
  status: string
}

const card = (
  issueId: string,
  changeSeq: number,
  status = "todo",
  version = changeSeq,
) => ({
  issueId,
  changeSeq,
  version,
  status,
})
const at = (changeSeq: number, incarnation = "a"): FeedCursor => ({
  incarnation,
  changeSeq,
})

/** A live copy of two issues after the head 10 of incarnation `a`. */
function live(): ProjectCopy<Card, string> {
  let copy = subscribing(emptyCopy<Card, string>())
  copy = subscribed(copy, { feed: 1, head: at(10), resumed: false })
  return pageArrived(copy, {
    feed: 1,
    issues: [card("1", 4), card("2", 9)],
    complete: true,
  })
}

describe("issue copy rules", () => {
  it("1: a higher change number wins, whatever brought it", () => {
    let copy = frameArrived(live(), {
      feed: 1,
      after: at(10),
      cursor: at(12),
      issues: [card("1", 12, "working")],
    })
    // A late read of an older state does not take the card back.
    copy = detailOpened(copy, "1")
    copy = detailRead(copy, { feed: 1, card: card("1", 6, "backlog"), data: "old" })
    expect(copy.held["1"]?.status).toBe("working")
  })

  it("2: frames apply once and in order; a missing one takes the feed down", () => {
    const copy = live()
    expect(frameFit(copy, { feed: 1, after: at(10) })).toBe("apply")
    expect(frameFit(copy, { feed: 1, after: at(8) })).toBe("stale")
    expect(frameFit(copy, { feed: 1, after: at(11) })).toBe("gap")
    expect(frameFit(copy, { feed: 1, after: at(10, "b") })).toBe("gap")
    expect(frameFit(copy, { feed: 0, after: at(10) })).toBe("stale")
    const gapped = frameArrived(copy, {
      feed: 1,
      after: at(11),
      cursor: at(13),
      issues: [card("1", 13)],
    })
    expect(gapped.phase).toBe("down")
    expect(gapped.held["1"]?.changeSeq).toBe(4)
  })

  it("3: live only after the last page", () => {
    let copy = subscribing(emptyCopy<Card, string>())
    copy = subscribed(copy, { feed: 1, head: at(10), resumed: false })
    copy = pageArrived(copy, {
      feed: 1,
      issues: [card("1", 4)],
      complete: false,
      cursor: 1,
    })
    expect(copy.phase).toBe("loading")
    expect(copy.pageCursor).toBe(1)
    copy = pageArrived(copy, { feed: 1, issues: [card("2", 9)], complete: true })
    expect(copy.phase).toBe("live")
  })

  it("4: a resumed feed keeps its pages and carries on paging", () => {
    let copy = subscribing(emptyCopy<Card, string>())
    copy = subscribed(copy, { feed: 1, head: at(10), resumed: false })
    copy = pageArrived(copy, {
      feed: 1,
      issues: [card("1", 4)],
      complete: false,
      cursor: 1,
    })
    copy = feedDown(copy, { feed: 1, connectionLost: true })
    copy = subscribing(copy)
    copy = subscribed(copy, { feed: 2, head: at(14), resumed: true })
    expect(copy.phase).toBe("loading")
    expect(copy.pageCursor).toBe(1)
    expect(copy.cursor).toEqual(at(10))
    expect(Object.keys(copy.held)).toEqual(["1"])
  })

  it("keeps why a feed went down until it is Live again", () => {
    let copy = subscribing(emptyCopy<Card, string>())
    copy = feedDown(copy, { feed: 1, connectionLost: false, code: "issues_unavailable" })
    expect(copy.phase).toBe("down")
    expect(copy.downBecause).toBe("issues_unavailable")
    copy = subscribing(copy)
    copy = subscribed(copy, { feed: 2, head: at(1), resumed: false })
    expect(copy.downBecause).toBe("issues_unavailable")
    copy = pageArrived(copy, { feed: 2, issues: [card("1", 1)], complete: true })
    expect(copy.phase).toBe("live")
    expect(copy.downBecause).toBeUndefined()
    copy = feedDown(copy, { feed: 2, connectionLost: true })
    expect(copy.downBecause).toBeUndefined()
  })

  it("5: not resumed pages a new copy beside the old and swaps it in one step", () => {
    let copy = feedDown(live(), { feed: 1, connectionLost: true })
    copy = subscribing(copy)
    copy = subscribed(copy, { feed: 2, head: at(3, "b"), resumed: false })
    expect(copy.phase).toBe("replacing")
    expect(Object.keys(copy.held)).toHaveLength(2)
    expect(canMove(copy, "1")).toBe(false)
    copy = frameArrived(copy, {
      feed: 2,
      after: at(3, "b"),
      cursor: at(4, "b"),
      issues: [card("1", 4, "done")],
    })
    // Never merged: the old copy is untouched until the swap.
    expect(copy.held["1"]?.status).toBe("todo")
    copy = pageArrived(copy, { feed: 2, issues: [card("1", 2)], complete: true })
    expect(copy.phase).toBe("live")
    expect(copy.incarnation).toBe("b")
    expect(copy.held["1"]?.status).toBe("done")
    expect(copy.held["2"]).toBeUndefined()
  })

  it("6: refused drops the copy, and late answers stay dropped", () => {
    let copy = detailOpened(live(), "1")
    copy = feedRefused(copy, { feed: 1, code: "issue_not_permitted" })
    expect(copy.phase).toBe("ended")
    expect(copy.ended).toBe("issue_not_permitted")
    copy = pageArrived(copy, { feed: 1, issues: [card("1", 20)], complete: true })
    copy = frameArrived(copy, {
      feed: 1,
      after: at(10),
      cursor: at(20),
      issues: [card("1", 20)],
    })
    copy = subscribing(copy)
    expect(copy.held).toEqual({})
    expect(copy.details).toEqual({})
    expect(copy.feed).toBe(1)
  })

  it("7: one pending move per card, settled by its own answer only", () => {
    let copy = moveSent(live(), { issueId: "1", requestId: "r1", to: "backlog" })
    expect(shownStatus(copy, copy.held["1"]!)).toBe("backlog")
    expect(canMove(copy, "1")).toBe(false)
    // A second drag of the same card is not taken.
    expect(moveSent(copy, { issueId: "1", requestId: "r2", to: "done" })).toBe(copy)
    copy = moveSent(copy, { issueId: "2", requestId: "r3", to: "done" })
    // Refused: only its own card goes back.
    copy = moveSettled(copy, { issueId: "2", requestId: "r3" })
    expect(shownStatus(copy, copy.held["2"]!)).toBe("todo")
    expect(copy.pending["1"]?.requestId).toBe("r1")
    // Taken after a newer frame: the newer frame stays.
    copy = frameArrived(copy, {
      feed: 1,
      after: at(10),
      cursor: at(15),
      issues: [card("1", 15, "todo")],
    })
    copy = moveSettled(copy, {
      issueId: "1",
      requestId: "r1",
      issue: card("1", 12, "backlog"),
    })
    expect(copy.held["1"]?.changeSeq).toBe(15)
    expect(copy.pending).toEqual({})
    // Lost with the connection: back, and not sent again.
    copy = moveSent(copy, { issueId: "1", requestId: "r4", to: "done" })
    copy = feedDown(copy, { feed: 1, connectionLost: true })
    expect(copy.pending).toEqual({})
    // Its late answer, if any, is dropped whole.
    expect(
      moveSettled(copy, { issueId: "1", requestId: "r4", issue: card("1", 40) }),
    ).toBe(copy)
  })

  it("8: a copy followed again is not Live until its new feed answers", () => {
    const again = subscribing(live())
    expect(again.phase).not.toBe("live")
    expect(canMove(again, "1")).toBe(false)
    const answered = subscribed(again, { feed: again.feed, head: at(10), resumed: true })
    expect(answered.phase).toBe("live")
    expect(canMove(answered, "1")).toBe(true)
  })

  it("8: no drags unless live", () => {
    const down = feedDown(live(), { feed: 1, connectionLost: false })
    expect(canMove(down, "1")).toBe(false)
    expect(canMove(live(), "1")).toBe(true)
    // Lagging keeps moves whose answers still come.
    const lagging = feedDown(
      moveSent(live(), { issueId: "1", requestId: "r", to: "done" }),
      {
        feed: 1,
        connectionLost: false,
      },
    )
    expect(lagging.pending["1"]?.requestId).toBe("r")
  })

  it("9: an open detail follows its card and keeps the newer of two reads", () => {
    let copy = detailOpened(live(), "1")
    expect(detailNeedsRead(copy, "1")).toBe(4)
    copy = detailReadSent(copy, "1", 4)
    expect(detailNeedsRead(copy, "1")).toBeUndefined()
    copy = frameArrived(copy, {
      feed: 1,
      after: at(10),
      cursor: at(11),
      issues: [card("1", 11)],
    })
    expect(detailNeedsRead(copy, "1")).toBe(11)
    copy = detailReadSent(copy, "1", 11)
    copy = detailRead(copy, { feed: 1, card: card("1", 11), data: "new" })
    copy = detailRead(copy, { feed: 1, card: card("1", 4), data: "old" })
    expect(copy.details["1"]?.data).toBe("new")
    expect(detailNeedsRead(copy, "1")).toBeUndefined()
  })

  it("9: a read that failed on an earlier feed leaves the current one's request", () => {
    let copy = detailReadSent(detailOpened(live(), "1"), "1", 4)
    copy = detailReadFailed(copy, { feed: 0, issueId: "1" })
    expect(copy.details["1"]?.requested).toBe(4)
    copy = detailReadFailed(copy, { feed: 1, issueId: "1" })
    expect(copy.details["1"]?.requested).toBe(0)
  })
})
