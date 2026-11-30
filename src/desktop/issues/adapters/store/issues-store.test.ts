import { describe, expect, it } from "vitest"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { issuesActions, issuesReducer } from "./issues-store"

const start = issuesReducer(undefined, { type: "init" })
const project = { kind: "issues", scope: "project" } as const

describe("what the Issues layout shows", () => {
  it("starts on the chosen project's issues", () => {
    expect(start.places.shown).toEqual(project)
  })

  it("shows the panes whenever a chat is brought to the front, even the one already there", () => {
    const panes = issuesReducer(start, workspaceActions.openSession({ sessionId: "s1" }))
    expect(panes.places.shown).toEqual({ kind: "panes" })
    const back = issuesReducer(panes, issuesActions.shown(project))
    const again = issuesReducer(back, workspaceActions.openSession({ sessionId: "s1" }))
    expect(again.places.shown).toEqual({ kind: "panes" })
  })

  it("shows a chosen project's issues, from every project's or from a chat", () => {
    const all = issuesReducer(
      start,
      issuesActions.shown({ kind: "issues", scope: "all" }),
    )
    const panes = issuesReducer(all, workspaceActions.openSession({ sessionId: "s1" }))
    for (const before of [all, panes]) {
      const chosen = issuesReducer(
        before,
        workspaceActions.selectChannel({ channelId: "p" }),
      )
      expect(chosen.places.shown).toEqual(project)
    }
  })

  it("stays in Agents when a chat opens there, since Agents draws the chat beside its list", () => {
    const agents = issuesReducer(
      start,
      issuesActions.shown({ kind: "agents", filter: "needsYou" }),
    )
    const opened = issuesReducer(
      agents,
      workspaceActions.openSession({ sessionId: "s1" }),
    )
    expect(opened.places.shown).toEqual({ kind: "agents", filter: "needsYou" })
    expect(opened.places).toBe(agents.places)
  })

  it("stays in Agents when a row opens its coordinator, and leaves when a project is chosen", () => {
    const agents = issuesReducer(
      start,
      issuesActions.shown({ kind: "agents", filter: "all" }),
    )
    const coordinator = issuesReducer(
      agents,
      workspaceActions.channelOpened({ channelId: "p", draftId: "d1", beside: false }),
    )
    expect(coordinator.places).toBe(agents.places)
    const left = issuesReducer(
      coordinator,
      workspaceActions.selectChannel({ channelId: "p" }),
    )
    expect(left.places.shown).toEqual({ kind: "issues", scope: "project" })
  })

  it("leaves the project copies alone when the place changes", () => {
    const panes = issuesReducer(start, workspaceActions.openSession({ sessionId: "s1" }))
    expect(panes.copies).toBe(start.copies)
  })
})

describe("notices", () => {
  it("keeps one notice per project, so one project's refusal does not hide another's", () => {
    const a = issuesReducer(
      start,
      issuesActions.moveNotMade({ project: "a", issueId: "i", code: "not_movable" }),
    )
    const b = issuesReducer(
      a,
      issuesActions.moveNotMade({ project: "b", issueId: "j", code: "not_movable" }),
    )
    expect(Object.keys(b.copies.notices).sort()).toEqual(["a", "b"])
    const id = b.copies.notices.a?.id ?? 0
    const seen = issuesReducer(b, issuesActions.noticeSeen({ project: "a", id }))
    expect(Object.keys(seen.copies.notices)).toEqual(["b"])
    expect(seen.places).toBe(b.places)
  })
})
