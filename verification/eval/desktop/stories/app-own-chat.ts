import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"

export default story(
  {
    rule: "APPCRED-002",
    scenario: "own-chat-in-auto",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app } = await installedApp(world, owner, "maker")
    try {
      assert.equal(
        await refusal(
          app.conversation.create({ conversationId: randomUUID(), approvalMode: "full" }),
        ),
        "forbidden",
        "an app may not start a full-access chat",
      )
      const own = randomUUID()
      await app.conversation.create({ conversationId: own, agent: AGENT })
      await app.conversation.submit(app.conversation.prepare(own, "from an app"))
      assert.equal(await settled(app, own, "from an app", abort), "completed")
      assert.equal((await app.conversation.read(own)).approvalMode, "auto")
      assert.ok(
        (await app.conversation.list({})).conversations.some(
          (row) => row.conversationId === own,
        ),
      )
      assert.ok(
        !(await owner.conversation.list({})).conversations.some(
          (row) => row.conversationId === own,
        ),
        "the owner's list does not show the app's chat",
      )
    } finally {
      app.close()
    }
  },
)
