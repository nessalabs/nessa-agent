import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPRIGHT-013",
    scenario: "every-group-and-no-more",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const chat = randomUUID()
    await owner.conversation.create({ conversationId: chat, agent: AGENT })
    const { app } = await installedApp(world, owner, "helper", ["everything"])
    try {
      const names = async (client: typeof owner) =>
        (await client.channels.list()).channels.map(({ channelId }) => channelId).sort()
      assert.deepEqual(await names(app), await names(owner))
      assert.equal((await app.conversation.read(chat)).conversationId, chat)
      assert.deepEqual(
        (await app.agents.list()).agents.map(({ agent }) => agent),
        (await owner.agents.list()).agents.map(({ agent }) => agent),
      )
      assert.equal(await refusal(app.agentAccounts.list()), "forbidden")
      assert.equal(await refusal(app.apps.installed()), "forbidden")
      assert.equal(
        await refusal(app.apps.issueCredential("helper", randomUUID())),
        "forbidden",
      )
    } finally {
      app.close()
    }
  },
)
