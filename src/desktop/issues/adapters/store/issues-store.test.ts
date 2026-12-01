import { describe, expect, it } from "vitest"
import { issuesActions, issuesReducer } from "./issues-store"

const start = issuesReducer(undefined, { type: "init" })
describe("what the Issues layout shows", () => {
  it("starts on every project's tasks", () => {
    expect(start.places.shown).toEqual({ kind: "all" })
  })

  it("leaves the project copies alone when the place changes", () => {
    const shown = issuesReducer(
      start,
      issuesActions.projectShown({ project: "p", draftId: "d1" }),
    )
    expect(shown.places.shown).toEqual({ kind: "project", project: "p" })
    expect(shown.copies).toBe(start.copies)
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
