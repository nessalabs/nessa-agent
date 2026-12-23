import type { IssueCard } from "@nessa/client/internal"
import { afterEach, describe, expect, it } from "vitest"
import { inMemoryIssues } from "./in-memory-issues"

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

const stops: AbortController[] = []
afterEach(() => {
  for (const stop of stops.splice(0)) stop.abort()
})

function followed() {
  const gateway = inMemoryIssues()
  const seen: IssueCard[] = []
  const stop = new AbortController()
  stops.push(stop)
  const options = { closedSince: 0, signal: stop.signal }
  void (async () => {
    for await (const { changes } of gateway.follow("default", options))
      for (const { issue } of changes) if (issue) seen.push(issue)
  })()
  return { gateway, seen }
}

const lastOf = (seen: readonly IssueCard[], issueId: string) =>
  seen.filter((card) => card.issueId === issueId).at(-1)

describe("the in-memory issues, as the gateway does", () => {
  it("sends a parent again when a child opens under it, closes, or moves away", async () => {
    const { gateway, seen } = followed()
    const parent = gateway.seed({ projectId: "default", title: "Parent" })
    const other = gateway.seed({ projectId: "default", title: "Other" })
    const child = gateway.seed({
      projectId: "default",
      title: "Child",
      parentId: parent.issueId,
    })
    await settle()
    expect(lastOf(seen, parent.issueId)).toMatchObject({ childCount: 1, doneChildren: 0 })
    gateway.touch(child.issueId, { status: "done" })
    await settle()
    expect(lastOf(seen, parent.issueId)).toMatchObject({ childCount: 1, doneChildren: 1 })
    gateway.touch(child.issueId, { parentId: other.issueId })
    await settle()
    expect(lastOf(seen, parent.issueId)).toMatchObject({ childCount: 0, doneChildren: 0 })
    expect(lastOf(seen, other.issueId)).toMatchObject({ childCount: 1, doneChildren: 1 })
  })

  it("pages one parent's children, closed ones too, and refuses a stranger", async () => {
    const gateway = inMemoryIssues()
    const parent = gateway.seed({ projectId: "default", title: "Parent" })
    gateway.seed({ projectId: "default", title: "Open", parentId: parent.issueId })
    gateway.seed({
      projectId: "default",
      title: "Done",
      parentId: parent.issueId,
      status: "done",
    })
    gateway.seed({ projectId: "default", title: "Not a child" })
    const page = await gateway.children(parent.issueId)
    expect(page.issues.map((card) => card.title)).toEqual(["Open", "Done"])
    await expect(gateway.children("iss_none")).rejects.toMatchObject({
      code: "issue_not_found",
    })
  })
})
