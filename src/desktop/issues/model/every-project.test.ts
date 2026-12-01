import { describe, expect, it } from "vitest"
import { everyCards, everyPhase, projectCounts } from "./every-project"
import {
  countsArrived,
  emptyCopy,
  feedRefused,
  subscribed,
  subscribing,
  type ProjectCopy,
} from "./issue-copy"

interface Card {
  issueId: string
  projectId: string
  changeSeq: number
  version: number
  status: string
}

const card = (issueId: string, projectId: string): Card => ({
  issueId,
  projectId,
  changeSeq: 1,
  version: 1,
  status: "todo",
})

const head = { incarnation: "inc", changeSeq: 1 }

function open(): ProjectCopy<Card> {
  const asked = subscribing(emptyCopy<Card>())
  return subscribed(asked, { feed: asked.feed, head, resumed: false })
}

const projectOf = (gatewayId: string, projectId: string) => `${gatewayId}:${projectId}`

describe("counts of every project", () => {
  it("takes counts on an open feed and drops them from an older one", () => {
    const copy = open()
    const counted = countsArrived(copy, {
      feed: copy.feed,
      projects: [
        { projectId: "a", open: 2 },
        { projectId: "b", open: 0 },
      ],
    })
    expect(counted.counts).toEqual({ a: 2, b: 0 })
    expect(countsArrived(copy, { feed: copy.feed - 1, projects: [] })).toBe(copy)
  })

  it("takes no counts before the feed opens or after it is refused", () => {
    const idle = emptyCopy<Card>()
    expect(countsArrived(idle, { feed: idle.feed, projects: [] })).toBe(idle)
    const copy = open()
    const refused = feedRefused(
      countsArrived(copy, { feed: copy.feed, projects: [{ projectId: "a", open: 1 }] }),
      { feed: copy.feed, code: "issue_not_permitted" },
    )
    expect(refused.counts).toBeUndefined()
    expect(countsArrived(refused, { feed: refused.feed, projects: [] })).toBe(refused)
  })

  it("adds every gateway's counts, is unknown until each open feed has counted, and leaves out ended feeds", () => {
    const one = open()
    const two = open()
    const counted = countsArrived(one, {
      feed: one.feed,
      projects: [{ projectId: "a", open: 2 }],
    })
    expect(
      projectCounts(
        [
          { gatewayId: "g1", copy: counted },
          { gatewayId: "g2", copy: two },
        ],
        projectOf,
      ),
    ).toEqual({ byProject: { "g1:a": 2 }, total: 2, known: false })
    const both = countsArrived(two, {
      feed: two.feed,
      projects: [{ projectId: "a", open: 1 }],
    })
    expect(
      projectCounts(
        [
          { gatewayId: "g1", copy: counted },
          { gatewayId: "g2", copy: both },
        ],
        projectOf,
      ),
    ).toEqual({ byProject: { "g1:a": 2, "g2:a": 1 }, total: 3, known: true })
    expect(projectCounts([], projectOf).known).toBe(false)
    const refused = feedRefused(open(), { feed: 1, code: "issues_not_offered" })
    expect(
      projectCounts(
        [
          { gatewayId: "g1", copy: counted },
          { gatewayId: "g3", copy: refused },
        ],
        projectOf,
      ),
    ).toEqual({ byProject: { "g1:a": 2 }, total: 2, known: true })
    expect(projectCounts([{ gatewayId: "g3", copy: refused }], projectOf).known).toBe(
      false,
    )
  })

  it("hides cards of a project the counts no longer name", () => {
    const copy = { ...open(), held: { "1": card("1", "a"), "2": card("2", "b") } }
    const counted = countsArrived(copy, {
      feed: copy.feed,
      projects: [{ projectId: "a", open: 1 }],
    })
    expect(
      everyCards([{ gatewayId: "g", copy: counted }], projectOf).map(
        (each) => each.project,
      ),
    ).toEqual(["g:a"])
  })

  it("leaves out a card only a sub-issue read brought", () => {
    const copy = {
      ...open(),
      held: { "1": card("1", "a"), "2": card("2", "a") },
      offBoard: { "2": true as const },
    }
    expect(
      everyCards([{ gatewayId: "g", copy }], projectOf).map((each) => each.card.issueId),
    ).toEqual(["1"])
  })

  it("shows the slowest open feed and ends only when every feed ended", () => {
    const live = { ...open(), phase: "live" as const }
    const loading = open()
    const ended = feedRefused(open(), { feed: 1, code: "x" })
    expect(
      everyPhase([
        { gatewayId: "a", copy: live },
        { gatewayId: "b", copy: loading },
        { gatewayId: "c", copy: ended },
      ]),
    ).toBe("loading")
    expect(everyPhase([{ gatewayId: "c", copy: ended }])).toBe("ended")
    expect(everyPhase([])).toBe("idle")
  })
})
