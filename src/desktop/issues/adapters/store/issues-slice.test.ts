import { describe, expect, it } from "vitest"
import { workspaceActions } from "../../../workspace/adapters/store/slice"
import { issuesActions, issuesReducer } from "./issues-slice"

const start = issuesReducer(undefined, { type: "init" })

describe("what the Issues layout shows", () => {
  it("shows the panes whenever a chat is brought to the front, even the one already there", () => {
    const panes = issuesReducer(start, workspaceActions.openSession({ sessionId: "s1" }))
    expect(panes.shown).toEqual({ kind: "panes" })
    const back = issuesReducer(panes, issuesActions.shown({ kind: "issues" }))
    const again = issuesReducer(back, workspaceActions.openSession({ sessionId: "s1" }))
    expect(again.shown).toEqual({ kind: "panes" })
  })

  it("shows a chosen project's issues", () => {
    const panes = issuesReducer(start, workspaceActions.openSession({ sessionId: "s1" }))
    const chosen = issuesReducer(
      panes,
      workspaceActions.selectChannel({ channelId: "p" }),
    )
    expect(chosen.shown).toEqual({ kind: "issues" })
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
    expect(Object.keys(b.notices).sort()).toEqual(["a", "b"])
    const id = b.notices.a?.id ?? 0
    const seen = issuesReducer(b, issuesActions.noticeSeen({ project: "a", id }))
    expect(Object.keys(seen.notices)).toEqual(["b"])
  })
})
