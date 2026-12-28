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
    await newChat(owner, { sessionId: chat, agent: AGENT })
    const { app } = await installedApp(world, owner, "helper", ["everything"])
    try {
      const names = async (client: typeof owner) =>
        (await everyProject(client)).channels
          .map(({ projectId: channelId }) => channelId)
          .sort()
      assert.deepEqual(await names(app), await names(owner))
      assert.equal((await app.sessions.get({ sessionId: chat })).sessionId, chat)
      assert.deepEqual(
        (await app.agents.list()).items.map(({ agent }) => agent),
        (await owner.agents.list()).items.map(({ agent }) => agent),
      )
      assert.equal(await refusal(app.agents.listAccounts()), "not_allowed")
      assert.equal(
        await refusal(app.plugins.list().then(({ items: apps }) => apps)),
        "not_allowed",
      )
      assert.equal(
        await refusal(
          app.plugins.issueCredential(
            { pluginId: "helper" },
            { requestId: randomUUID() },
          ),
        ),
        "not_allowed",
      )
    } finally {
      app.close()
    }
  },
)
