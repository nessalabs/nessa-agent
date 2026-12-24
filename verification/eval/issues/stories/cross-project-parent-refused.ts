import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, everyIssue, refusal } from "../client.ts"
import { secondProject } from "../projects.ts"
import { WITH_PROJECTS, agentWorld } from "../world.ts"

export default story(
  {
    rule: "ISSUE-005",
    scenario: "cross-project-parent-is-refused",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ people }) => {
    await asOwner(people, async (client) => {
      const other = await secondProject(client)
      const parent = (
        await client.calls.issues.create({ projectId: "default", title: "Here" })
      ).issue
      const opened = await refusal(
        client.calls.issues
          .create({ projectId: other, title: "There", parent: parent.issueId })
          .then(({ issue }) => issue),
      )
      assert.equal(opened?.code, "issue_parent_other_project")
      assert.deepEqual(
        (await everyIssue(client, other)).map((card) => card.title),
        [],
        "the refused issue was opened in the other project",
      )
      const there = (
        await client.calls.issues.create({ projectId: other, title: "There" })
      ).issue
      const moved = await refusal(
        client.calls.issues
          .update({
            issue: there.issueId,
            version: there.version,
            parent: parent.issueId,
          })
          .then(({ issue }) => issue),
      )
      assert.equal(moved?.code, "issue_parent_other_project")
      const after = (await client.calls.issues.get({ issue: there.issueId })).issue
      assert.equal(after.version, there.version)
      assert.equal(after.parentId, undefined)
      assert.equal(
        (await client.calls.issues.get({ issue: parent.issueId })).issue.version,
        parent.version,
      )
    })
  },
)
