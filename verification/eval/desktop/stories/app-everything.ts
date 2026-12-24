import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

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
    await newChat(owner, { conversationId: chat, agent: AGENT })
    const { app } = await installedApp(world, owner, "helper", ["everything"])
    try {
      const names = async (client: typeof owner) =>
        (await everyProject(client)).channels.map(({ channelId }) => channelId).sort()
      assert.deepEqual(await names(app), await names(owner))
      assert.equal(
        (await app.calls.sessions.get({ conversationId: chat })).conversationId,
        chat,
      )
      assert.deepEqual(
        (await app.calls.agents.list()).agents.map(({ agent }) => agent),
        (await owner.calls.agents.list()).agents.map(({ agent }) => agent),
      )
      assert.equal(await refusal(app.calls.agents.listAccounts()), "forbidden")
      assert.equal(
        await refusal(app.calls.plugins.list().then(({ apps }) => apps)),
        "forbidden",
      )
      assert.equal(
        await refusal(
          app.calls.plugins.issueCredential(
            { appId: "helper" },
            { requestId: randomUUID() },
          ),
        ),
        "forbidden",
      )
    } finally {
      app.close()
    }
  },
)
