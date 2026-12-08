import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asOwner, endpoint, everyIssue, refusal } from "../client.ts"
import { WITH_PROJECTS, gatewayWorld } from "../world.ts"

const NO_SUCH_PARENT = "iss_00000000000000000000000000000000"

export default story(
  {
    rule: "ISSUE-004",
    scenario: "refused-open-leaves-no-thread",
    needs: WITH_PROJECTS,
    world: gatewayWorld(),
  },
  async ({ world }) => {
    await asOwner(endpoint(world), async (client) => {
      const threads = async () => (await client.conversation.list({})).conversations
      const parent = await client.issues.create({
        projectId: "default",
        title: "A real parent",
      })
      const before = (await threads()).length
      await client.issues.create({
        projectId: "default",
        title: "Under a real parent",
        parent: parent.issueId,
        startLead: { agent: "claude" },
      })
      assert.equal((await threads()).length, before + 1, "a lead thread was started")
      const title = "Under no parent"
      const opened = await refusal(
        client.issues.create({
          projectId: "default",
          title,
          parent: NO_SUCH_PARENT,
          startLead: { agent: "claude" },
        }),
      )
      assert.equal(opened?.code, "issue_not_found")
      const after = await threads()
      assert.deepEqual(
        after.filter((each) => each.title === title),
        [],
      )
      assert.equal(after.length, before + 1, "the refused open left its thread")
      const issues = await everyIssue(client)
      assert.deepEqual(
        issues.filter((each) => each.title === title),
        [],
      )
    })
  },
)
