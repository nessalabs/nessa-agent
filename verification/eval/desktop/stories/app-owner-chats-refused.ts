import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { nessaClient, story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { newChat, sendText, stopTurnOf } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPCRED-002",
    scenario: "owners-chats-refused",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const chat = randomUUID()
    await newChat(owner, { conversationId: chat, agent: AGENT })
    await sendText(owner, chat, "the owner's turn")
    assert.equal(await settled(owner, chat, "the owner's turn", abort), "completed")
    const { app } = await installedApp(world, owner, "nosy")
    try {
      const listed = await app.calls.sessions.list()
      assert.ok(
        !listed.conversations.some((row) => row.conversationId === chat),
        "the app does not list the owner's chat",
      )
      const read = await refusal(app.calls.sessions.get({ conversationId: chat }))
      assert.notEqual(read, "allowed", "the app cannot read the owner's chat")
      const { executionTargets } = await nessaClient()
      const [target] = executionTargets(
        await owner.calls.sessions.get({ conversationId: chat }),
      )
      const attempts: [string, () => Promise<unknown>][] = [
        ["send", () => sendText(app, chat, "an app writing in the owner's chat")],
        [
          "messageStatus",
          () =>
            app.calls.sessions.getNote({ conversationId: chat, requestId: randomUUID() }),
        ],
      ]
      assert.ok(target, "the owner's chat has a turn to stop")
      attempts.push(["stop", () => stopTurnOf(app, target)])
      for (const [what, attempt] of attempts)
        assert.equal(
          await refusal(attempt()),
          read,
          `the app's ${what} on the owner's chat is refused as its read is`,
        )
    } finally {
      app.close()
    }
  },
)
