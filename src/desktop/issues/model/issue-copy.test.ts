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
  feedLive,
  following,
  changesArrived,
  moveSent,
  moveSettled,
  providerOnly,
  shownStatus,
  startArrived,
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

const feed = 1

function live(): ProjectCopy<Card, string> {
  const opened = following(emptyCopy<Card, string>())
  const issues = [card("1", 4), card("2", 9)]
  return feedLive(startArrived(opened, { feed, issues }), { feed })
}

describe("issue copy rules", () => {
  it("[IFEED-008|test|newest-wins] a higher change number wins, whatever brought it", () => {
    let copy = changesArrived(live(), { feed, issues: [card("1", 12, "working")] })
    copy = detailOpened(copy, "1")
    copy = detailRead(copy, { feed, card: card("1", 6, "backlog"), data: "old" })
    expect(copy.held["1"]?.status).toBe("working")
    expect(changesArrived(copy, { feed, issues: [card("1", 12)] })).toBe(copy)
    expect(changesArrived(copy, { feed: 0, issues: [card("1", 13)] })).toBe(copy)
  })

  it("[IFEED-009|test|first-copy-in-parts] shows a first copy as it comes, and is live only when it is whole", () => {
    let copy = following(emptyCopy<Card, string>())
    copy = startArrived(copy, { feed, issues: [card("1", 4)] })
    expect(copy.phase).toBe("loading")
    copy = changesArrived(copy, { feed, issues: [card("2", 9)] })
    expect(Object.keys(copy.held)).toEqual(["1", "2"])
    expect(copy.phase).toBe("loading")
    copy = feedLive(copy, { feed })
    expect(copy.phase).toBe("live")
  })

  it("[IFEED-010|test|why-it-is-down] keeps why it went down until it is live again", () => {
    let copy = following(emptyCopy<Card, string>())
    copy = feedDown(copy, { feed, code: "temporarily_unavailable" })
    expect(copy.phase).toBe("down")
    expect(copy.downBecause).toBe("temporarily_unavailable")
    copy = changesArrived(copy, { feed, issues: [card("1", 1)] })
    expect(copy.downBecause).toBe("temporarily_unavailable")
    copy = feedLive(copy, { feed })
    expect(copy.downBecause).toBeUndefined()
    copy = feedDown(copy, { feed, catchingUp: true })
    expect([copy.phase, copy.downBecause]).toEqual(["catchingUp", undefined])
  })

  it("[IFEED-009|test|a-new-start-replaces-all] a new start replaces every card and reads open tasks again, shown as they were until then", () => {
    let copy = detailRead(detailOpened(live(), "1"), {
      feed,
      card: card("1", 4),
      data: "text",
    })
    const epoch = copy.children["1"]!.epoch
    copy = startArrived(copy, { feed, issues: [card("1", 2, "done")] })
    expect(copy.held).toEqual({ "1": card("1", 2, "done") })
    expect(detailNeedsRead(copy, "1")).toBe(2)
    expect(copy.details["1"]?.data).toBe("text")
    expect(copy.children["1"]).toEqual({ epoch: epoch + 1, phase: "want" })
  })

  it("[IFEED-011|test|refused] refused drops the copy, and late answers stay dropped", () => {
    let copy = detailOpened(live(), "1")
    copy = feedRefused(copy, { feed: 1, code: "issue_not_permitted" })
    expect(copy.phase).toBe("ended")
    expect(copy.ended).toBe("issue_not_permitted")
    copy = startArrived(copy, { feed, issues: [card("1", 20)] })
    copy = changesArrived(copy, { feed, issues: [card("1", 20)] })
    copy = feedLive(following(copy), { feed })
    expect(copy.held).toEqual({})
    expect(copy.details).toEqual({})
    expect(copy.feed).toBe(1)
  })

  it("[IFEED-012|test|one-move-a-card] one pending move per card, settled by its own answer only", () => {
    let copy = moveSent(live(), { issueId: "1", requestId: "r1", to: "backlog" })
    expect(shownStatus(copy, copy.held["1"]!)).toBe("backlog")
    expect(canMove(copy, "1")).toBe(false)
    expect(moveSent(copy, { issueId: "1", requestId: "r2", to: "done" })).toBe(copy)
    copy = moveSent(copy, { issueId: "2", requestId: "r3", to: "done" })
    copy = moveSettled(copy, { issueId: "2", requestId: "r3" })
    expect(shownStatus(copy, copy.held["2"]!)).toBe("todo")
    expect(copy.pending["1"]?.requestId).toBe("r1")
    copy = changesArrived(copy, { feed, issues: [card("1", 15, "todo")] })
    copy = moveSettled(copy, {
      issueId: "1",
      requestId: "r1",
      issue: card("1", 12, "backlog"),
    })
    expect(copy.held["1"]?.changeSeq).toBe(15)
    expect(copy.pending).toEqual({})
    copy = moveSent(copy, { issueId: "1", requestId: "r4", to: "done" })
    copy = feedDown(copy, { feed })
    expect(copy.pending["1"]?.requestId).toBe("r4")
    expect(moveSettled(copy, { issueId: "1", requestId: "r4" }).pending).toEqual({})
  })

  it("[IFEED-010|test|moves-only-while-live] takes no moves unless it is live", () => {
    expect(canMove(live(), "1")).toBe(true)
    expect(canMove(feedDown(live(), { feed }), "1")).toBe(false)
    const again = following(live())
    expect([again.phase, canMove(again, "1")]).toEqual(["catchingUp", false])
    expect(canMove(feedLive(again, { feed: again.feed }), "1")).toBe(true)
  })

  it("[IFEED-013|test|open-task-follows-its-card] an open detail follows its card and keeps the newer of two reads", () => {
    let copy = detailOpened(live(), "1")
    expect(detailNeedsRead(copy, "1")).toBe(4)
    copy = detailReadSent(copy, "1", 4)
    expect(detailNeedsRead(copy, "1")).toBeUndefined()
    copy = changesArrived(copy, { feed, issues: [card("1", 11)] })
    expect(detailNeedsRead(copy, "1")).toBe(11)
    copy = detailReadSent(copy, "1", 11)
    copy = detailRead(copy, { feed: 1, card: card("1", 11), data: "new" })
    copy = detailRead(copy, { feed: 1, card: card("1", 4), data: "old" })
    expect(copy.details["1"]?.data).toBe("new")
    expect(detailNeedsRead(copy, "1")).toBeUndefined()
  })

  it("[IFEED-013|test|a-late-failed-read] a read that failed on an earlier feed leaves the current one's request", () => {
    let copy = detailReadSent(detailOpened(live(), "1"), "1", 4)
    copy = detailReadFailed(copy, { feed: 0, issueId: "1" })
    expect(copy.details["1"]?.requested).toBe(4)
    copy = detailReadFailed(copy, { feed: 1, issueId: "1" })
    expect(copy.details["1"]?.requested).toBe(0)
  })
})

describe("providerOnly", () => {
  it("drops a provider card whose saved mirror the issue feed already shows", () => {
    expect(
      providerOnly([{ issueId: "2" }, { issueId: "remote" }], live()).map(
        (each) => each.issueId,
      ),
    ).toEqual(["remote"])
  })
})
