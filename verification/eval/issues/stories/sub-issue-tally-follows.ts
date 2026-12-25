import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, openProjectTasks, ownerWindow, row } from "../window/issues-view.ts"
import { subRowsRead } from "../window/sub-issues.ts"

export default story(
  {
    rule: "IBOARD-006",
    scenario: "tally-follows-a-child-done",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, secondProject)
    const [first, second] = await asApp(people, async (client) => {
      const parent = (await client.issues.create({ projectId, title: "The parent" }))
        .issue
      const made = []
      for (const part of ["Part one", "Part two"])
        made.push(
          (
            await client.issues.create({
              projectId,
              title: part,
              parentIssueId: parent.issueId,
            })
          ).issue,
        )
      return made
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProjectTasks(page)
    await row(page, "The parent").click()
    await subRowsRead(
      page,
      {
        count: "0 of 2 done",
        meter: "0",
        rows: [
          { status: "todo", title: "Part one" },
          { status: "todo", title: "Part two" },
        ],
      },
      "before any child is done",
    )
    await asApp(people, (client) =>
      client.issues
        .setStatus({
          issueId: first.issueId,
          ifRevision: first.revision,
          action: "close",
        })
        .then(({ issue }) => issue),
    )
    await subRowsRead(
      page,
      {
        count: "1 of 2 done",
        meter: "50",
        rows: [
          { status: "todo", title: "Part two" },
          { status: "done", title: "Part one" },
        ],
      },
      "after the first child is closed on the gateway",
    )
    await asApp(people, (client) =>
      client.issues
        .setStatus({
          issueId: second.issueId,
          ifRevision: second.revision,
          action: "close",
        })
        .then(({ issue }) => issue),
    )
    await subRowsRead(
      page,
      {
        count: "2 of 2 done",
        meter: "100",
        rows: [
          { status: "done", title: "Part one" },
          { status: "done", title: "Part two" },
        ],
      },
      "after both children are closed",
    )
    assert.deepEqual(window.errors(), [])
  },
)
