import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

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
          newChat(app, { conversationId: randomUUID(), approvalMode: "full" }),
        ),
        "forbidden",
        "an app may not start a full-access chat",
      )
      const own = randomUUID()
      await newChat(app, { conversationId: own, agent: AGENT })
      await sendText(app, own, "from an app")
      assert.equal(await settled(app, own, "from an app", abort), "completed")
      assert.equal(
        (await app.calls.sessions.get({ conversationId: own })).approvalMode,
        "auto",
      )
      assert.ok(
        (await app.calls.sessions.list()).conversations.some(
          (row) => row.conversationId === own,
        ),
      )
      assert.ok(
        !(await owner.calls.sessions.list()).conversations.some(
          (row) => row.conversationId === own,
        ),
        "the owner's list does not show the app's chat",
      )
    } finally {
      app.close()
    }
  },
)
