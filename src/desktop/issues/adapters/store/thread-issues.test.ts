import type { IssueCard } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import { emptyCopy } from "../../model/issue-copy"
import type { IssueDetailData } from "../../application/ports"
import type { IssuesCopy } from "./issues-slice"
import { everyProject } from "../../model/feed-key"
import { sharedBoard } from "../../model/board-key"
import { selectIssuesOfThread } from "./thread-issues"

const card = (number: number, more: Partial<IssueCard>): IssueCard =>
  ({
    issueId: `iss_${number}`,
    number,
    title: `Issue ${number}`,
    status: "working",
    helpers: [],
    ...more,
  }) as IssueCard

const copy = (...cards: IssueCard[]): IssuesCopy => ({
  ...emptyCopy<IssueCard, IssueDetailData>(),
  held: Object.fromEntries(cards.map((each) => [each.issueId, each])),
})

const remote = qualifyEntityId("box", "ch_aaaaaaaaaa")

const state = (
  projects: Record<string, IssuesCopy>,
  listedAs: Record<string, string> = {},
) => ({
  issues: { copies: { projects } },
  workspace: { listedAs },
})

describe("the issues a thread is on", () => {
  const projects = {
    default: copy(
      card(3, { lead: { sessionId: "c1", startedAtMs: 1 } }),
      card(1, { helpers: [{ sessionId: "c1", startedAtMs: 1 }] }),
      card(2, { lead: { sessionId: "c2", startedAtMs: 1 } }),
    ),
    [remote]: copy(card(9, { lead: { sessionId: "c1", startedAtMs: 1 } })),
  }

  it("CHATMOVE-009: still finds them once the chat runs on a box", () => {
    const there = qualifyEntityId("box", "c1")
    const moved = selectIssuesOfThread(state(projects, { c1: there }), there)
    expect(moved.map((each) => each.number)).toEqual([1, 3])
  })

  it("lists each issue it leads or helps on, by number, with its role", () => {
    expect(
      selectIssuesOfThread(state(projects), "c1").map((each) => [each.number, each.role]),
    ).toEqual([
      [1, "helper"],
      [3, "lead"],
    ])
  })

  it("keeps a thread on another gateway apart from a local one with the same raw id", () => {
    const listed = selectIssuesOfThread(state(projects), qualifyEntityId("box", "c1"))
    expect(listed.map((each) => [each.project, each.number])).toEqual([[remote, 9]])
  })

  it("finds a thread on a board shared from a reached gateway by its id there", () => {
    const board = sharedBoard({ kind: "person", id: "p" }, "guest:k.1", "ch_b")
    const held = state({
      [board]: copy(card(4, { lead: { sessionId: "c1", startedAtMs: 1 } })),
    })
    const listed = selectIssuesOfThread(held, qualifyEntityId("guest:k.1", "c1"))
    expect(listed.map((each) => [each.project, each.number])).toEqual([[board, 4]])
    expect(selectIssuesOfThread(held, "c1")).toEqual([])
  })

  it("answers the same list while the copies are unchanged, and an empty one for no issues", () => {
    const held = state(projects)
    expect(selectIssuesOfThread(held, "c1")).toBe(selectIssuesOfThread(held, "c1"))
    expect(selectIssuesOfThread(held, "nobody")).toBe(selectIssuesOfThread(held, "c3"))
  })

  it("finds a thread's issue in every project's feed when no project's own list is open", () => {
    const every = everyProject("local")
    const listed = selectIssuesOfThread(
      state({
        [every]: copy(
          card(4, { projectId: "p1", lead: { sessionId: "c7", startedAtMs: 1 } }),
        ),
      }),
      "c7",
      (_gateway, projectId) => `project-${projectId}`,
    )
    expect(listed.map((each) => [each.project, each.number, each.role])).toEqual([
      ["project-p1", 4, "lead"],
    ])
  })

  it("lists an issue once when both its project's list and every project's feed hold it", () => {
    const one = card(5, {
      projectId: "default",
      lead: { sessionId: "c8", startedAtMs: 1 },
    })
    const listed = selectIssuesOfThread(
      state({ default: copy(one), [everyProject("local")]: copy(one) }),
      "c8",
    )
    expect(listed.map((each) => [each.project, each.number])).toEqual([["default", 5]])
  })
})
