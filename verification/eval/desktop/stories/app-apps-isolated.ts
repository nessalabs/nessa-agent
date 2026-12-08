import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPCRED-002",
    scenario: "apps-isolated",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.client()
    const first = await installedApp(world, owner, "first")
    const lister = await installedApp(world, owner, "lister", ["list"])
    try {
      const own = randomUUID()
      await first.app.conversation.create({ conversationId: own, agent: AGENT })
      await lister.app.conversation.list({})
      assert.equal(
        await refusal(lister.app.conversation.create({ conversationId: randomUUID() })),
        "forbidden",
        "a list-only app cannot create",
      )
      assert.ok(
        !(await lister.app.conversation.list({})).conversations.some(
          (row) => row.conversationId === own,
        ),
        "one app does not list another app's chat",
      )
    } finally {
      first.app.close()
      lister.app.close()
    }
  },
)
