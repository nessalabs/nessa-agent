import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import {
  activity,
  AGENT,
  appWorld,
  audited,
  connectApp,
  install,
  installedApp,
  journaled,
} from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPCRED-004",
    scenario: "uninstall-erases",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app, credential, principal } = await installedApp(world, owner, "leaving")
    try {
      const chat = randomUUID()
      await newChat(app, { conversationId: chat, agent: AGENT })
      await sendText(app, chat, "before leaving")
      assert.equal(await settled(app, chat, "before leaving", abort), "completed")
      assert.ok(
        (await app.calls.sessions.list()).conversations.some(
          (row) => row.conversationId === chat,
        ),
        "the app lists the chat it talked in",
      )
      assert.equal((await activity(owner, "leaving"))?.conversations, 1)
      await owner.calls.plugins.uninstall(
        { appId: "leaving" },
        { requestId: randomUUID() },
      )
      assert.notEqual(
        await refusal(app.calls.sessions.list()),
        "allowed",
        "the open session ends",
      )
      assert.notEqual(
        await refusal(connectApp(world, credential).then((client) => client.close())),
        "allowed",
        "the credential signs in no more",
      )
      assert.ok(await audited(world, "leaving", "app_credential", "revoked"))
      assert.ok(await audited(world, "leaving", "app_conversations", "erased"))
      assert.ok(
        (await journaled(world, principal, "entered")).length > 0,
        "the journal has the app's session",
      )
      await waitFor(
        async () => (await journaled(world, principal, "ended")).length,
        (count) => count > 0,
        abort,
        "the journal to record the app's closed session",
      )
      await install(owner, "leaving", ["chats.read"])
      assert.equal(
        (await activity(owner, "leaving"))?.conversations,
        0,
        "installed again, it starts with nothing",
      )
    } finally {
      app.close()
    }
  },
)
