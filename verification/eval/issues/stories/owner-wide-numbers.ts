import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner } from "../client.ts"
import { ISSUE_CARDS } from "../records/issues.ts"
import { WITH_PROJECTS, agentWorld } from "../world.ts"
import { secondProject } from "../projects.ts"

export default story(
  {
    rule: "ISSUE-001",
    scenario: "owner-wide-list-shows-the-same-numbers",
    needs: WITH_PROJECTS,
    world: agentWorld(),
  },
  async ({ world, people }) => {
    const opened = await asOwner(people, async (client) => {
      const other = await secondProject(client)
      const made = []
      for (const projectId of ["default", other, "default", other])
        made.push(
          (await client.calls.issues.create({ projectId, title: `In ${projectId}` }))
            .issue,
        )
      return made
    })
    const numbers = opened.map((issue) => issue.number)
    assert.equal(new Set(numbers).size, numbers.length, `numbers ${numbers.join(", ")}`)
    const listed = await world.records.read<{ issueId: string; projectId: string }>(
      ISSUE_CARDS,
    )
    for (const issue of opened) {
      const row = listed.find((each) => each.value.issueId === issue.issueId)
      assert.ok(row, `#${issue.number} is in the owner-wide list`)
      assert.deepEqual(row.key, [issue.number])
      assert.equal(row.value.projectId, issue.projectId)
    }
  },
)
